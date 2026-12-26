//! Blobs from the others in the tool's network, who serve what the tool
//! needs on their device (`serving.rs`).

use std::{collections::HashSet, time::Duration};

use iroh::EndpointId;
use iroh_blobs::{
    Hash,
    api::downloader::Downloader,
    protocol::{ChunkRanges, ChunkRangesExt, ChunkRangesSeq, GetRequest},
    util::connection_pool,
};
use tool::{Author, ToolId};
use tool_store::{MAX_BLOB_BYTES, ToolStore};

use super::needed::NamedIn;
use crate::{Blobs, p2panda_ids::endpoint_id};

/// Why a blob could not be fetched from someone.
pub(crate) enum PeerFetchError {
    /// Larger than any blob may be, by a size checked against its hash:
    /// nobody is asked for it again.
    TooLarge(u64),
    Failed(String),
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const SIZE_TIMEOUT: Duration = Duration::from_secs(15);
const FETCH_TIMEOUT: Duration = Duration::from_secs(60);

/// As p2panda names every protocol of a network, so the downloader reaches
/// the same protocol the tool's nodes serve their blobs on.
fn blobs_alpn_in(tool_id: ToolId) -> Vec<u8> {
    p2panda_core::Hash::digest([iroh_blobs::ALPN, tool_id.as_bytes().as_slice()].concat())
        .as_bytes()
        .to_vec()
}

/// Dials only within the tool's network, on the node's own endpoint.
pub(super) fn downloader_in(tool_id: ToolId, blobs: &Blobs, iroh: &iroh::Endpoint) -> Downloader {
    let mut dialing = connection_pool::Options::default();
    dialing.connect_timeout = CONNECT_TIMEOUT;
    Downloader::builder(blobs.store(), iroh)
        .alpn(blobs_alpn_in(tool_id))
        .pool_options(dialing)
        .build()
}

/// The author of the operation that names the blob, then everyone else who
/// wrote in its topic.
pub(super) fn list_peers_that_may_have_blob(
    store: &ToolStore,
    me: &Author,
    named_in: &NamedIn,
) -> Vec<EndpointId> {
    let mut authors = vec![named_in.author];
    if let Ok(others) = store.authors(&named_in.topic) {
        authors.extend(others);
    }
    let mut seen = HashSet::new();
    authors
        .into_iter()
        .filter(|author| author != me && seen.insert(*author))
        .filter_map(|author| endpoint_id(&author))
        .collect()
}

/// Fetches the blob into `blobs` from the first of `peers` that serves it.
/// Its last chunk comes first: it says how large the blob is, verified
/// against the hash, so nobody can fill this device.
pub(super) async fn fetch_blob_from_peers(
    downloader: &Downloader,
    blobs: &Blobs,
    hash: Hash,
    peers: Vec<EndpointId>,
) -> Result<(), PeerFetchError> {
    let failed = |error: String| PeerFetchError::Failed(error);
    let last_chunk = GetRequest::new(
        hash,
        ChunkRangesSeq::from_ranges([ChunkRanges::last_chunk()]),
    );
    tokio::time::timeout(SIZE_TIMEOUT, downloader.download(last_chunk, peers.clone()))
        .await
        .map_err(|_| failed("it took too long to say its size".to_string()))?
        .map_err(|error| failed(error.to_string()))?;
    let held = blobs.store().observe(hash).await;
    let size = held
        .map_err(|error| failed(error.to_string()))?
        .validated_size()
        .ok_or_else(|| failed("nobody said its size".to_string()))?;
    if size > MAX_BLOB_BYTES {
        return Err(PeerFetchError::TooLarge(size));
    }
    tokio::time::timeout(FETCH_TIMEOUT, downloader.download(hash, peers))
        .await
        .map_err(|_| failed("it took too long".to_string()))?
        .map_err(|error| failed(error.to_string()))
}

#[cfg(test)]
mod tests {
    use iroh_blobs::BlobsProtocol;

    use super::*;

    async fn store() -> (tempfile::TempDir, Blobs) {
        let folder = tempfile::tempdir().unwrap();
        let blobs = Blobs::open(folder.path()).await.unwrap();
        (folder, blobs)
    }

    async fn endpoint() -> iroh::Endpoint {
        iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
            .bind()
            .await
            .unwrap()
    }

    /// Whoever serves a blob, a device learns its size before it fetches
    /// it.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_blob_over_the_cap_is_refused_before_it_is_fetched() {
        let (_theirs, provider_blobs) = store().await;
        let too_large = vec![1u8; MAX_BLOB_BYTES as usize + 1];
        let kept = provider_blobs.put(too_large).await.unwrap();
        let fits = provider_blobs.put(b"a picture".to_vec()).await.unwrap();
        let provider = endpoint().await;
        let _router = iroh::protocol::Router::builder(provider.clone())
            .accept(
                iroh_blobs::ALPN,
                BlobsProtocol::new(provider_blobs.store(), None),
            )
            .spawn();
        let (_ours, blobs) = store().await;
        let me = endpoint().await;
        // No address lookup here, as the tool's network has.
        let _connected = me.connect(provider.addr(), iroh_blobs::ALPN).await.unwrap();
        let downloader = Downloader::new(blobs.store(), &me);
        let peers = vec![provider.id()];

        let refused = fetch_blob_from_peers(&downloader, &blobs, kept.hash(), peers.clone()).await;
        assert!(matches!(refused, Err(PeerFetchError::TooLarge(_))));
        assert!(!blobs.has(kept.hash()).await);
        // Only its last chunk came.
        let held = blobs.store().observe(kept.hash()).await.unwrap();
        assert!(!held.is_complete());

        assert!(
            fetch_blob_from_peers(&downloader, &blobs, fits.hash(), peers)
                .await
                .is_ok()
        );
        assert!(blobs.has(fits.hash()).await);
    }
}

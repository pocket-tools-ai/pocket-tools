//! What the node does with the relay the app hands it (`tool-relay` says
//! what a relay is): it hands it blobs and takes them from it.

pub(crate) mod sync;

use iroh_blobs::{Hash as IrohHash, protocol::ChunkRanges};
pub use tool_relay::{
    AuthorLog, BlobRelay, Got, Heights, OperationRelay, RelayedOperation, Relays, Synced,
};

use crate::{
    Blobs,
    blobs::{MAX_BLOB_BYTES, blob_hash},
};

/// Hands the blob to the relay, unless it has it.
pub(crate) async fn upload_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), anyhow::Error> {
    if relay.size(&blob_hash(hash)).await?.is_some() {
        return Ok(());
    }
    let encoded = blobs
        .store()
        .export_bao(hash, ChunkRanges::all())
        .bao_to_vec()
        .await?;
    relay.put(&blob_hash(hash), encoded.into()).await
}

/// Why a blob could not be fetched from someone.
pub(crate) enum Missed {
    /// Larger than any blob may be: nobody is asked for it again.
    TooLarge(u64),
    Failed(String),
}

/// Takes the blob from the relay into `blobs` in one request, which stops
/// at the blob's size if it is larger than any may be, so nobody can fill
/// this device, and checking every chunk against the hash.
pub(crate) async fn download_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), Missed> {
    let got = relay
        .get(&blob_hash(hash), MAX_BLOB_BYTES)
        .await
        .map_err(|error| Missed::Failed(error.to_string()))?;
    let encoded = match got {
        Got::Missing => return Err(Missed::Failed("the relay does not have it".to_string())),
        Got::TooLarge(size) => return Err(Missed::TooLarge(size)),
        Got::Encoded(encoded) => encoded,
    };
    blobs
        .store()
        .import_bao_bytes(hash, ChunkRanges::all(), encoded)
        .await
        .map_err(|error| Missed::Failed(format!("it does not match its hash: {error}")))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tool::BlobHash;
    use tool_relay::testing::MemRelay;

    use super::*;

    /// A relay that counts what a download asks of it.
    #[derive(Default)]
    struct Counted {
        relay: MemRelay,
        blobs_asked_for: AtomicUsize,
    }

    #[async_trait::async_trait]
    impl BlobRelay for Counted {
        async fn size(&self, _: &BlobHash) -> Result<Option<u64>, anyhow::Error> {
            panic!("a download does not ask the size apart")
        }

        async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<Got, anyhow::Error> {
            self.blobs_asked_for.fetch_add(1, Ordering::SeqCst);
            self.relay.get(blob, max_size).await
        }

        async fn put(&self, blob: &BlobHash, encoded: bytes::Bytes) -> Result<(), anyhow::Error> {
            self.relay.put(blob, encoded).await
        }
    }

    async fn store() -> (tempfile::TempDir, Blobs) {
        let folder = tempfile::tempdir().unwrap();
        let blobs = Blobs::open(folder.path()).await.unwrap();
        (folder, blobs)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_blob_comes_from_the_relay_in_one_request() {
        let counted = Counted::default();
        let (_theirs, theirs) = store().await;
        let picture = theirs.put(vec![7u8; 100_000]).await.unwrap();
        upload_blob(&theirs, &counted.relay, picture.hash())
            .await
            .unwrap();

        let (_ours, ours) = store().await;
        assert!(download_blob(&ours, &counted, picture.hash()).await.is_ok());
        assert!(ours.has(picture.hash()).await);
        assert_eq!(counted.blobs_asked_for.load(Ordering::SeqCst), 1);
    }

    /// The size at the front of an encoding is all a device takes of a blob
    /// larger than any may be.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_blob_over_the_cap_at_the_relay_is_refused_by_its_size() {
        let counted = Counted::default();
        let too_large = MAX_BLOB_BYTES + 1;
        let hash = IrohHash::new(b"larger than any blob may be");
        let only_its_size = too_large.to_le_bytes().to_vec();
        counted
            .put(&blob_hash(hash), only_its_size.into())
            .await
            .unwrap();

        let (_ours, ours) = store().await;
        let refused = download_blob(&ours, &counted, hash).await;
        assert!(matches!(refused, Err(Missed::TooLarge(size)) if size == too_large));
        assert!(!ours.has(hash).await);
        assert_eq!(counted.blobs_asked_for.load(Ordering::SeqCst), 1);
    }

    /// A relay cannot pass off more than the size it says: the encoding of
    /// a blob that size is only so long.
    #[tokio::test(flavor = "multi_thread")]
    async fn an_encoding_longer_than_its_size_is_refused() {
        let relay = MemRelay::default();
        let hash = IrohHash::new(b"says little, holds much");
        let mut encoded = 10u64.to_le_bytes().to_vec();
        encoded.extend(vec![0u8; 1_000_000]);
        relay.put(&blob_hash(hash), encoded.into()).await.unwrap();

        let (_ours, ours) = store().await;
        let refused = download_blob(&ours, &relay, hash).await;
        assert!(matches!(refused, Err(Missed::Failed(_))));
        assert!(!ours.has(hash).await);
    }
}

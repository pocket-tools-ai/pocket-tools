//! What the node does with the relay the app hands it (`tool-relay` says
//! what a relay is): it hands it blobs and takes them from it.

pub(crate) mod sync;

use std::sync::Arc;

use iroh_blobs::{Hash as IrohHash, protocol::ChunkRanges};
use p2panda::VerifyingKey;
use p2panda_store::SqliteStore;
use tool::TopicId;
pub use tool_relay::{
    AuthorLog, BlobRelay, Got, Heights, OperationRelay, RelayedOperation, Relays, Synced,
};

use crate::{
    Blobs, ToolNodeError, ToolStore,
    blobs::{MAX_BLOB_BYTES, blob_hash, upload::upload_named_in_log},
    envelope::p2panda_topic,
    peers::Peers,
};
use sync::{Imports, RelayHooks, RelaySync};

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

/// The node's one sync with the relay, as each of its parts reaches it.
/// Without a relay, nothing of this does anything. Cheap to clone: every
/// clone is the same sync.
#[derive(Clone)]
pub(crate) struct NodeRelay(Option<Arc<RelaySync>>);

impl NodeRelay {
    /// Starts keeping the tool in step with `relays`, if given: a log's
    /// blobs reach the relay before its operations do, and whoever wrote
    /// what comes from it is dialed through `peers`.
    pub(crate) fn start(
        relays: Option<Relays>,
        store: &ToolStore,
        blobs: &Blobs,
        logs: &SqliteStore,
        peers: Option<Arc<Peers>>,
    ) -> Self {
        NodeRelay(relays.map(|relays| {
            let (store, blobs, blob_relay) = (store.clone(), blobs.clone(), relays.blobs);
            let hooks = RelayHooks {
                before_upload: Box::new(move |topic, log, from| {
                    let (store, blobs, relay) = (store.clone(), blobs.clone(), blob_relay.clone());
                    Box::pin(async move {
                        upload_named_in_log(&store, &blobs, relay.as_ref(), topic, log, from).await
                    })
                }),
                heard_from: Box::new(move |author| {
                    let peers = peers.clone();
                    Box::pin(async move {
                        if let Some(peers) = peers {
                            peers.meet(author).await;
                        }
                    })
                }),
            };
            Arc::new(RelaySync::start(relays.operations, logs.clone(), hooks))
        }))
    }

    /// From now on the topic is kept in step with the relay too.
    pub(crate) fn add(&self, topic_id: TopicId, importer: impl Imports + 'static) {
        if let Some(relay) = &self.0 {
            relay.add(p2panda_topic(&topic_id), importer);
        }
    }

    /// Syncs without waiting for the next round.
    pub(crate) fn nudge(&self) {
        if let Some(relay) = &self.0 {
            relay.nudge();
        }
    }

    /// Whether the relay holds all `author` published in the tool, and with
    /// it the blobs it names. False without a relay.
    pub(crate) async fn holds_all_of(&self, author: VerifyingKey) -> Result<bool, ToolNodeError> {
        match &self.0 {
            Some(relay) => relay.holds_all_of(author).await,
            None => Ok(false),
        }
    }

    pub(crate) fn stop(&self) {
        if let Some(relay) = &self.0 {
            relay.stop();
        }
    }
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

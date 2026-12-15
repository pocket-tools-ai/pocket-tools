//! What the node does with the relay the app hands it (`tool-relay` says
//! what a relay is): it hands it blobs and takes them from it.

pub(crate) mod sync;

use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use iroh_blobs::{Hash as IrohHash, protocol::ChunkRanges};
use p2panda::{Topic, VerifyingKey, operation::Operation, streams::StreamPublisher};
use p2panda_store::SqliteStore;
use tokio::{
    sync::{Notify, watch},
    task::AbortHandle,
};
use tool::TopicId;
pub use tool_relay::{
    AuthorLog, BlobRelay, Got, Heights, OperationRelay, RelayedOperation, Relays, Synced,
};

use crate::{
    Blobs, ToolNodeError, VersionOp,
    blobs::{MAX_BLOB_BYTES, blob_hash},
    envelope::p2panda_topic,
    spaces::ToolSpaces,
    topics::ToolTopics,
};
use sync::{TopicHeights, holds_all_of, import, our_heights_of, pull, push};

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

const SHORTEST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// The node's one sync with the relay, over every topic it has open.
/// Without a relay, nothing of this does anything. Cheap to clone: every
/// clone is the same sync.
#[derive(Clone)]
pub(crate) struct NodeRelay(Option<Arc<Syncing>>);

struct Syncing {
    relay: Arc<dyn OperationRelay>,
    /// p2panda's own store of the tool's logs, as signed.
    logs: SqliteStore,
    wake: Notify,
    /// What the relay held of each topic when last asked.
    held: watch::Sender<TopicHeights>,
    running: OnceLock<AbortHandle>,
}

/// The topics a node has open, which its sync with the relay goes over.
pub(crate) struct SyncedTopics {
    pub versions: StreamPublisher<VersionOp>,
    pub topics: Arc<ToolTopics>,
    pub spaces: Arc<ToolSpaces>,
}

impl SyncedTopics {
    async fn open_now(&self) -> Vec<Topic> {
        let versions_topic = self.topics.store.versions_topic_id();
        let mut open = vec![versions_topic];
        open.extend(self.topics.open_topics.ids().await);
        open.extend(self.spaces.open_spaces.ids().await);
        open.iter().map(p2panda_topic).collect()
    }

    /// p2panda takes what came from the relay into the topic it is of.
    async fn import(&self, topic: Topic, operations: Vec<Operation>) -> Result<(), anyhow::Error> {
        let topic_id = TopicId::from(*topic.as_bytes());
        if topic_id == self.topics.store.versions_topic_id() {
            return import(&self.versions, operations).await;
        }
        if let Some(open) = self.topics.open_topics.get(&topic_id).await {
            return import(&open.importer(), operations).await;
        }
        if let Some(open) = self.spaces.open_spaces.get(&topic_id).await {
            return import(&open.importer(), operations).await;
        }
        // Closed while the relay was being asked: it comes the next time
        // the topic is open.
        Ok(())
    }
}

impl NodeRelay {
    pub(crate) fn new(relays: Option<&Relays>, logs: &SqliteStore) -> Self {
        NodeRelay(relays.map(|relays| {
            Arc::new(Syncing {
                relay: relays.operations.clone(),
                logs: logs.clone(),
                wake: Notify::new(),
                held: watch::Sender::default(),
                running: OnceLock::new(),
            })
        }))
    }

    /// Keeps every topic the node has open in step with the relay, until
    /// stopped. Asks the relay again soon while operations come or go, and
    /// less and less often while none do. A nudge, which is this device
    /// publishing or opening a topic, asks at once.
    pub(crate) fn start(&self, synced: SyncedTopics) {
        let Some(syncing) = self.0.clone() else {
            return;
        };
        let running = tokio::spawn({
            let syncing = syncing.clone();
            async move {
                let mut wait = SHORTEST_WAIT;
                loop {
                    let anything_came_or_went = match syncing.exchange(&synced).await {
                        Ok(anything_came_or_went) => anything_came_or_went,
                        Err(error) => {
                            log::warn!("Could not sync with the relay: {error}");
                            false
                        }
                    };
                    wait = if anything_came_or_went {
                        SHORTEST_WAIT
                    } else {
                        (wait * 2).min(LONGEST_WAIT)
                    };
                    let nudged = tokio::time::timeout(wait, syncing.wake.notified())
                        .await
                        .is_ok();
                    if nudged {
                        wait = SHORTEST_WAIT;
                    }
                }
            }
        });
        let _ = syncing.running.set(running.abort_handle());
    }

    /// Syncs without waiting for the next round.
    pub(crate) fn nudge(&self) {
        if let Some(syncing) = &self.0 {
            syncing.wake.notify_one();
        }
    }

    /// Whether the relay holds every operation `author` published in the
    /// topics. False without a relay.
    pub(crate) async fn holds_all_of(
        &self,
        topics: &[TopicId],
        author: VerifyingKey,
    ) -> Result<bool, ToolNodeError> {
        let Some(syncing) = &self.0 else {
            return Ok(false);
        };
        let held = syncing.held.borrow().clone();
        let topics = topics.iter().map(p2panda_topic);
        holds_all_of(&held, &syncing.logs, topics, author)
            .await
            .map_err(|error| ToolNodeError::Relay(error.to_string()))
    }

    pub(crate) fn stop(&self) {
        if let Some(running) = self.0.as_ref().and_then(|syncing| syncing.running.get()) {
            running.abort();
        }
    }
}

impl Syncing {
    /// One exchange over every topic open now. Says whether anything came
    /// or went.
    async fn exchange(&self, synced: &SyncedTopics) -> Result<bool, anyhow::Error> {
        let relay = self.relay.as_ref();
        let mut ours = our_heights_of(&self.logs, synced.open_now().await).await?;
        let mut anything_came = false;
        let theirs = loop {
            let pulled = pull(relay, &mut ours).await?;
            if pulled.operations.is_empty() {
                break pulled.theirs;
            }
            anything_came = true;
            for (topic, operations) in pulled.operations {
                synced.import(topic, operations).await?;
            }
        };
        let pushed = push(relay, &self.logs, theirs).await?;
        self.held.send_replace(pushed.held);
        Ok(anything_came || pushed.anything_went)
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

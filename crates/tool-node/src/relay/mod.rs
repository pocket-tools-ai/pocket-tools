//! Keeping a node's operations in step with the relay the app hands it
//! (`tool-relay` says what a relay is). Its blobs reach the relay apart, from
//! the node's blobs.

pub(crate) mod sync;

use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use p2panda::{Topic, VerifyingKey, operation::Operation, streams::StreamPublisher};
use p2panda_store::SqliteStore;
use tokio::{
    sync::{Notify, watch},
    task::AbortHandle,
};
use tool::TopicId;
use tool_store::VersionOp;

pub use tool_relay::{
    AuthorLog, BlobRelay, Got, Heights, OperationRelay, RelayedOperation, Relays, Synced,
};

use crate::{ToolNodeError, p2panda_ids::p2panda_topic, spaces::ToolSpaces, topics::ToolTopics};
use sync::{TopicHeights, holds_all_of, import, our_heights_of, pull, push};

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
            return import(&open.operations.importer(), operations).await;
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

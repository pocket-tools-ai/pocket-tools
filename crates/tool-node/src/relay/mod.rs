//! Keeping a node's operations in step with the relay the app hands it
//! (`tool-relay` says what a relay is). Its blobs reach the relay apart, from
//! the node's blobs.

pub(crate) mod sync;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

use p2panda::{Topic, VerifyingKey, operation::Operation, streams::StreamPublisher};
use p2panda_store::SqliteStore;
use serde::Serialize;
use tokio::sync::{
    broadcast::{self, error::RecvError},
    watch,
};
use tool::{ToolId, TopicId};
use tool_relay::OperationRelay;
use tool_store::{StoreEvent, VersionOp};

use crate::{
    NodeEvent, ToolNodeError,
    open_topic::{Task, spawn},
    p2panda_ids::p2panda_topic,
    spaces::ToolSpaces,
    topics::ToolTopics,
};
use sync::{RelayState, TopicHeights, holds_all_of, our_heights_of};

const SHORTEST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// The topics a node has open, which its sync with the relay goes over.
pub(crate) struct SyncedTopics {
    pub versions: StreamPublisher<VersionOp>,
    pub versions_id: TopicId,
    pub topics: Arc<ToolTopics>,
    pub spaces: Arc<ToolSpaces>,
}

impl SyncedTopics {
    pub(crate) fn open_ids(&self) -> BTreeSet<TopicId> {
        let mut open = BTreeSet::from([self.versions_id]);
        open.extend(self.topics.open_topics.open_ids().borrow().iter());
        open.extend(self.spaces.open_spaces.open_ids().borrow().iter());
        open
    }

    fn open_now(&self) -> BTreeSet<Topic> {
        self.open_ids().iter().map(p2panda_topic).collect()
    }

    /// p2panda takes what came from the relay into the topic it is of, and
    /// this resolves once it has dealt with all of it.
    async fn import(&self, topic: Topic, operations: Vec<Operation>) -> Result<(), ToolNodeError> {
        let topic_id = TopicId::from(*topic.as_bytes());
        if topic_id == self.versions_id {
            return import(&self.versions, operations).await;
        }
        if let Some(open) = self.topics.open_topics.get(&topic_id) {
            return import(&open.operations.importer(), operations).await;
        }
        if let Some(open) = self.spaces.open_spaces.get(&topic_id) {
            return import(&open.importer(), operations).await;
        }
        // Closed while the relay was being asked: it comes the next time
        // the topic is open.
        Ok(())
    }
}

async fn import<M: Serialize>(
    importer: &StreamPublisher<M>,
    operations: Vec<Operation>,
) -> Result<(), ToolNodeError> {
    let processed = importer
        .import(futures::stream::iter(operations))
        .await
        .map_err(ToolNodeError::relay)?;
    processed.await.map_err(ToolNodeError::relay)
}

/// What sets off an exchange with the relay before the next round is due:
/// the store ingesting an operation, this device's or anyone's, a private
/// topic's members changing, which writes to its space, and a topic opening.
struct SyncTriggers {
    store: broadcast::Receiver<StoreEvent>,
    node: broadcast::Receiver<NodeEvent>,
    topics: watch::Receiver<BTreeSet<TopicId>>,
    spaces: watch::Receiver<BTreeSet<TopicId>>,
}

impl SyncTriggers {
    /// Whatever happened until now counts as seen.
    fn clear(&mut self) {
        self.store = self.store.resubscribe();
        self.node = self.node.resubscribe();
        self.topics.mark_unchanged();
        self.spaces.mark_unchanged();
    }

    /// Never once the node is gone.
    async fn next(&mut self) {
        loop {
            tokio::select! {
                event = self.store.recv() => match event {
                    // Some went unheard: one of them may wake it.
                    Ok(StoreEvent::OperationIngested) | Err(RecvError::Lagged(_)) => return,
                    Ok(_) => {}
                    Err(RecvError::Closed) => std::future::pending::<()>().await,
                },
                event = self.node.recv() => match event {
                    Ok(NodeEvent::MembersChanged(_)) | Err(RecvError::Lagged(_)) => return,
                    Ok(_) => {}
                    Err(RecvError::Closed) => std::future::pending::<()>().await,
                },
                opened = self.topics.changed() => match opened {
                    Ok(()) => return,
                    Err(_) => std::future::pending::<()>().await,
                },
                opened = self.spaces.changed() => match opened {
                    Ok(()) => return,
                    Err(_) => std::future::pending::<()>().await,
                },
            }
        }
    }
}

struct Syncing {
    relay: Arc<dyn OperationRelay>,
    /// The tool's, which the relay is told as it stores.
    tool_id: ToolId,
    /// p2panda's own store of the tool's logs, as signed.
    logs: SqliteStore,
    synced: Arc<SyncedTopics>,
    relay_state: RelayState,
    held: watch::Sender<TopicHeights>,
}

impl Syncing {
    /// One exchange over every topic open now. Says whether anything came
    /// or went.
    async fn exchange(&mut self) -> Result<bool, ToolNodeError> {
        let relay = self.relay.as_ref();
        let open = self.synced.open_now();
        self.relay_state.keep_only(&open);
        self.relay_state.fetch_changes(relay, &open).await?;
        let before = our_heights_of(&self.logs, open.iter().copied()).await?;
        let mut ours = before.clone();
        loop {
            let wanted = self.relay_state.wanted(&ours);
            if wanted.is_empty() {
                break;
            }
            let came = relay
                .operations(&wanted)
                .await
                .map_err(ToolNodeError::relay)?;
            if came.is_empty() {
                break;
            }
            for (topic, operations) in came {
                self.synced.import(topic, operations).await?;
            }
            // What came counts by what p2panda kept: what it refused, or a
            // fork of what this device has, is asked for again only in the
            // next exchange.
            let now = our_heights_of(&self.logs, wanted.keys().copied()).await?;
            let grew = now.iter().any(|(topic, now)| ours.get(topic) != Some(now));
            ours.extend(now);
            if !grew {
                break;
            }
        }
        let missing = self.relay_state.missing(&self.logs, &ours).await?;
        let anything_went = !missing.is_empty();
        if anything_went {
            let refused = relay
                .store(&self.tool_id, missing.clone())
                .await
                .map_err(ToolNodeError::relay)?;
            self.relay_state.stored(&missing, refused);
        }
        self.held
            .send_replace(self.relay_state.relay_heights.clone());
        Ok(ours != before || anything_went)
    }

    /// Asks the relay again soon while operations come or go, and less and
    /// less often while none do, unless something wakes it.
    async fn run(mut self, mut wakes: SyncTriggers) {
        let mut wait = SHORTEST_WAIT;
        loop {
            wakes.clear();
            let anything_came_or_went = match self.exchange().await {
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
            if tokio::time::timeout(wait, wakes.next()).await.is_ok() {
                wait = SHORTEST_WAIT;
            }
        }
    }
}

/// The node's one sync with the relay, over every topic it has open, for as
/// long as this is held.
pub(crate) struct NodeRelay {
    logs: SqliteStore,
    synced: Arc<SyncedTopics>,
    held: watch::Receiver<TopicHeights>,
    syncing: Task,
}

impl NodeRelay {
    pub(crate) fn start(
        relay: Arc<dyn OperationRelay>,
        tool_id: ToolId,
        logs: &SqliteStore,
        synced: SyncedTopics,
        store_events: broadcast::Receiver<StoreEvent>,
        node_events: broadcast::Receiver<NodeEvent>,
    ) -> Self {
        let synced = Arc::new(synced);
        let (held, held_now) = watch::channel(BTreeMap::new());
        let wakes = SyncTriggers {
            store: store_events,
            node: node_events,
            topics: synced.topics.open_topics.open_ids(),
            spaces: synced.spaces.open_spaces.open_ids(),
        };
        let syncing = Syncing {
            relay,
            tool_id,
            logs: logs.clone(),
            synced: synced.clone(),
            relay_state: RelayState::default(),
            held,
        };
        NodeRelay {
            logs: logs.clone(),
            synced,
            held: held_now,
            syncing: spawn(syncing.run(wakes)),
        }
    }

    /// Whether the relay holds every operation `author` published in the
    /// topics open now.
    pub(crate) async fn holds_all_of(&self, author: VerifyingKey) -> Result<bool, ToolNodeError> {
        let held = self.held.borrow().clone();
        let open = self.synced.open_now();
        holds_all_of(&held, &self.logs, open, author).await
    }

    pub(crate) fn stop(&self) {
        self.syncing.abort();
    }
}

//! Only operations: blobs reach the relay from `blobs/sync.rs`.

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
use tool::{NetworkId, TopicId};
use tool_relay::OperationRelay;
use tool_store::{StoreEvent, VersionOp};

use crate::{
    NodeEvent, ToolNodeError,
    open_topic::{Task, spawn},
    p2panda_ids::p2panda_topic,
    topics::ToolTopics,
};
use sync::{RelayState, TopicHeights, holds_all_of, our_heights_of};

const SHORTEST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(30);

pub(crate) struct SyncedTopics {
    pub versions: StreamPublisher<VersionOp>,
    pub versions_id: TopicId,
    pub topics: Arc<ToolTopics>,
}

impl SyncedTopics {
    pub(crate) fn open_ids(&self) -> BTreeSet<TopicId> {
        let mut open = BTreeSet::from([self.versions_id]);
        open.extend(self.topics.open_topics.open_ids().borrow().iter());
        open
    }

    fn open_now(&self) -> BTreeSet<Topic> {
        self.open_ids().iter().map(p2panda_topic).collect()
    }

    async fn import(&self, topic: Topic, operations: Vec<Operation>) -> Result<(), ToolNodeError> {
        let topic_id = TopicId::from(*topic.as_bytes());
        if topic_id == self.versions_id {
            return import(&self.versions, operations).await;
        }
        if let Some(open) = self.topics.open_topics.get(&topic_id) {
            return import(&open.importer(), operations).await;
        }
        // Closed while the relay was asked: it comes the next time it opens.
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

/// A private topic's members changing counts, as it writes to its space.
struct SyncTriggers {
    store: broadcast::Receiver<StoreEvent>,
    node: broadcast::Receiver<NodeEvent>,
    topics: watch::Receiver<BTreeSet<TopicId>>,
}

impl SyncTriggers {
    fn clear(&mut self) {
        self.store = self.store.resubscribe();
        self.node = self.node.resubscribe();
        self.topics.mark_unchanged();
    }

    async fn next(&mut self) {
        loop {
            tokio::select! {
                event = self.store.recv() => match event {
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
            }
        }
    }
}

struct Syncing {
    relay: Arc<dyn OperationRelay>,
    network_id: NetworkId,
    signed_logs: SqliteStore,
    synced: Arc<SyncedTopics>,
    relay_state: RelayState,
    relay_heights: watch::Sender<TopicHeights>,
}

impl Syncing {
    /// Says whether anything came or went.
    async fn exchange(&mut self) -> Result<bool, ToolNodeError> {
        let relay = self.relay.as_ref();
        let open = self.synced.open_now();
        self.relay_state.keep_only(&open);
        self.relay_state.fetch_changes(relay, &open).await?;
        let before = our_heights_of(&self.signed_logs, open.iter().copied()).await?;
        let mut ours = before.clone();
        loop {
            let wanted = self.relay_state.list_missing_here(&ours);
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
            // Counted by what p2panda kept: what it refused would otherwise be
            // asked for again without end.
            let now = our_heights_of(&self.signed_logs, wanted.keys().copied()).await?;
            let grew = now.iter().any(|(topic, now)| ours.get(topic) != Some(now));
            ours.extend(now);
            if !grew {
                break;
            }
        }
        let missing = self
            .relay_state
            .list_missing_on_relay(&self.signed_logs, &ours)
            .await?;
        let anything_went = !missing.is_empty();
        if anything_went {
            let refused = relay
                .store(&self.network_id, missing.clone())
                .await
                .map_err(ToolNodeError::relay)?;
            self.relay_state.record_stored(&missing, refused);
        }
        self.relay_heights
            .send_replace(self.relay_state.relay_heights.clone());
        Ok(ours != before || anything_went)
    }

    async fn run(mut self, mut triggers: SyncTriggers) {
        let mut wait = SHORTEST_WAIT;
        loop {
            triggers.clear();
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
            if tokio::time::timeout(wait, triggers.next()).await.is_ok() {
                wait = SHORTEST_WAIT;
            }
        }
    }
}

pub(crate) struct NodeRelay {
    signed_logs: SqliteStore,
    synced: Arc<SyncedTopics>,
    relay_heights: watch::Receiver<TopicHeights>,
    syncing: Task,
}

impl NodeRelay {
    pub(crate) fn start(
        relay: Arc<dyn OperationRelay>,
        network_id: NetworkId,
        signed_logs: &SqliteStore,
        synced: SyncedTopics,
        store_events: broadcast::Receiver<StoreEvent>,
        node_events: broadcast::Receiver<NodeEvent>,
    ) -> Self {
        let synced = Arc::new(synced);
        let (relay_heights, relay_heights_now) = watch::channel(BTreeMap::new());
        let triggers = SyncTriggers {
            store: store_events,
            node: node_events,
            topics: synced.topics.open_topics.open_ids(),
        };
        let syncing = Syncing {
            relay,
            network_id,
            signed_logs: signed_logs.clone(),
            synced: synced.clone(),
            relay_state: RelayState::default(),
            relay_heights,
        };
        NodeRelay {
            signed_logs: signed_logs.clone(),
            synced,
            relay_heights: relay_heights_now,
            syncing: spawn(syncing.run(triggers)),
        }
    }

    pub(crate) async fn holds_all_of(&self, author: VerifyingKey) -> Result<bool, ToolNodeError> {
        let relay_heights = self.relay_heights.borrow().clone();
        let open = self.synced.open_now();
        holds_all_of(&relay_heights, &self.signed_logs, open, author).await
    }

    pub(crate) async fn wait_until_versions_synced(&self) {
        let versions = p2panda_topic(&self.synced.versions_id);
        let mut relay_heights = self.relay_heights.clone();
        // Fails only once the node closes.
        let _ = relay_heights
            .wait_for(|heights| heights.contains_key(&versions))
            .await;
    }

    pub(crate) fn stop(&self) {
        self.syncing.abort();
    }
}

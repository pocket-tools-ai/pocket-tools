//! Keeping the tool in step with the relay: for each open topic, taking in
//! what the relay has beyond this device, and handing it what this device
//! has beyond it.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
    time::Duration,
};

use futures::{TryStreamExt, future::BoxFuture};
use p2panda::{
    Topic, VerifyingKey,
    operation::{LogId, Operation},
    streams::StreamPublisher,
};
use p2panda_core::SeqNum;
use p2panda_store::{SqliteStore, logs::LogStore, topics::TopicStore};
use serde::Serialize;
use tokio::{
    sync::{Notify, watch},
    task::AbortHandle,
};
use tool::BundleHash;
use tool_relay::held_by_relay;

use super::{AuthorLog, Heights, OperationRelay, RelayedOperation, upload_blob};
use crate::{ToolNode, ToolNodeError};

const SHORTEST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// What this device holds of a topic's logs, in its p2panda store.
async fn our_heights(store: &SqliteStore, topic: &Topic) -> Result<Heights, anyhow::Error> {
    let logs: BTreeMap<VerifyingKey, Vec<LogId>> = store.resolve(topic).await?;
    let mut heights = Heights::new();
    for (author, log_ids) in logs {
        let Some(log_heights) = store.get_log_heights(&author, &log_ids).await? else {
            continue;
        };
        heights.extend(
            log_heights
                .into_iter()
                .map(|(log_id, height)| (AuthorLog { author, log_id }, height)),
        );
    }
    Ok(heights)
}

async fn operations_after(
    store: &SqliteStore,
    log: &AuthorLog,
    after: Option<SeqNum>,
) -> Result<Vec<RelayedOperation>, anyhow::Error> {
    let operations: Vec<Operation> = store
        .log_entries(&log.author, &log.log_id, after, None)?
        .map_err(anyhow::Error::from)
        .and_then(|entry| async move { Ok(Operation::try_from(entry.entry)?) })
        .try_collect()
        .await?;
    Ok(operations
        .into_iter()
        .map(|operation| RelayedOperation {
            header: operation.header,
            body: operation.body,
        })
        .collect())
}

/// Where a topic takes in operations that came some other way than
/// p2panda's own sync, whatever the topic carries.
#[async_trait::async_trait]
pub(crate) trait Imports: Send + Sync {
    /// p2panda checks what arrives and drops what it already has.
    async fn import(&self, operations: Vec<Operation>) -> Result<(), anyhow::Error>;
}

#[async_trait::async_trait]
impl<M: Serialize + Send + Sync + 'static> Imports for StreamPublisher<M> {
    async fn import(&self, operations: Vec<Operation>) -> Result<(), anyhow::Error> {
        StreamPublisher::import(self, futures::stream::iter(operations))
            .await
            .map_err(|error| anyhow::anyhow!("{error}"))?;
        Ok(())
    }
}

/// What the rest of the node does as the relay sync goes.
pub(crate) struct RelayHooks {
    /// Called before a log's operations from this one on are handed to the
    /// relay: whoever finds an operation there finds its blobs there.
    pub before_upload: Box<
        dyn Fn(Topic, AuthorLog, SeqNum) -> BoxFuture<'static, Result<(), anyhow::Error>>
            + Send
            + Sync,
    >,
    /// Called for whoever wrote an operation that came from the relay: they
    /// may be online now.
    pub heard_from: Box<dyn Fn(VerifyingKey) -> BoxFuture<'static, ()> + Send + Sync>,
}

type Importers = Arc<Mutex<HashMap<Topic, Arc<dyn Imports>>>>;
/// What the relay held of each topic when last asked.
type Held = HashMap<Topic, Heights>;

/// The one sync with the relay a node runs, over every topic it has open.
pub(crate) struct RelaySync {
    importers: Importers,
    held: watch::Receiver<Held>,
    wake: Arc<Notify>,
    logs: SqliteStore,
    syncing: AbortHandle,
}

struct Syncing {
    relay: Arc<dyn OperationRelay>,
    logs: SqliteStore,
    hooks: RelayHooks,
    importers: Importers,
    held: watch::Sender<Held>,
}

struct Exchanged {
    held: Held,
    anything_came_or_went: bool,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl RelaySync {
    pub(crate) fn start(
        relay: Arc<dyn OperationRelay>,
        logs: SqliteStore,
        hooks: RelayHooks,
    ) -> Self {
        let importers = Importers::default();
        let (held_sender, held) = watch::channel(Held::new());
        let wake = Arc::new(Notify::new());
        let syncing = Syncing {
            relay,
            logs: logs.clone(),
            hooks,
            importers: importers.clone(),
            held: held_sender,
        };
        RelaySync {
            importers,
            held,
            logs,
            syncing: tokio::spawn(syncing.run(wake.clone())).abort_handle(),
            wake,
        }
    }

    /// From now on the topic is kept in step with the relay too. What the
    /// relay has of it goes in through `importer`.
    pub(crate) fn add(&self, topic: Topic, importer: impl Imports + 'static) {
        locked(&self.importers).insert(topic, Arc::new(importer));
        self.nudge();
    }

    /// Syncs without waiting for the next round.
    pub(crate) fn nudge(&self) {
        self.wake.notify_one();
    }

    /// Whether the relay holds everything `author` wrote in every topic.
    pub(crate) async fn holds_all_of(&self, author: VerifyingKey) -> Result<bool, ToolNodeError> {
        let topics: Vec<Topic> = locked(&self.importers).keys().copied().collect();
        let held = self.held.borrow().clone();
        for topic in topics {
            let Some(held) = held.get(&topic) else {
                return Ok(false);
            };
            let mine = our_heights(&self.logs, &topic)
                .await
                .map_err(|error| ToolNodeError::Relay(error.to_string()))?;
            let delivered = mine
                .into_iter()
                .filter(|(log, _)| log.author == author)
                .all(|(log, height)| held.get(&log).is_some_and(|held| *held >= height));
            if !delivered {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(crate) fn stop(&self) {
        self.syncing.abort();
        locked(&self.importers).clear();
    }
}

impl Syncing {
    /// One exchange with the relay over every topic: takes in what it has
    /// beyond this device, then hands it what this device has beyond it,
    /// each in one request. Ours are read before what arrives is taken in,
    /// so what arrived counts by what came, not by the store. Gives what
    /// the relay holds of each topic now, of every log: the relay itself
    /// only says where it differs from the heights it is sent.
    async fn exchange(
        &self,
        importers: &BTreeMap<Topic, Arc<dyn Imports>>,
    ) -> Result<Exchanged, anyhow::Error> {
        let mut ours = BTreeMap::new();
        for topic in importers.keys() {
            ours.insert(*topic, our_heights(&self.logs, topic).await?);
        }
        let mut anything_came_or_went = false;
        // The relay gives a topic's operations some at a time: it is asked
        // again from where they end, until none come.
        let mut theirs: BTreeMap<Topic, Heights> = loop {
            let synced = self.relay.sync(&ours).await?;
            let theirs = ours
                .iter()
                .map(|(topic, sent)| (*topic, held_by_relay(sent, synced.get(topic))))
                .collect();
            let mut any_came = false;
            for (topic, synced) in synced {
                let Some(importer) = importers.get(&topic) else {
                    continue;
                };
                if synced.operations.is_empty() {
                    continue;
                }
                any_came = true;
                let ours = ours.entry(topic).or_default();
                for operation in &synced.operations {
                    let height = ours.entry(operation.log()).or_default();
                    *height = (*height).max(operation.seq());
                    (self.hooks.heard_from)(operation.header.verifying_key).await;
                }
                let operations = synced.operations.into_iter().map(Operation::from);
                importer.import(operations.collect()).await?;
            }
            if !any_came {
                break theirs;
            }
            anything_came_or_went = true;
        };
        let mut missing = BTreeMap::new();
        let mut held = Held::new();
        for topic in importers.keys() {
            let theirs = theirs.remove(topic).unwrap_or_default();
            let mut held_of_topic = theirs.clone();
            let mut missing_of_topic = Vec::new();
            for (log, height) in our_heights(&self.logs, topic).await? {
                let relay_height = theirs.get(&log).copied();
                if relay_height.is_some_and(|relay_height| relay_height >= height) {
                    continue;
                }
                let from = relay_height.map_or(0, |height| height + 1);
                (self.hooks.before_upload)(*topic, log, from).await?;
                missing_of_topic.extend(operations_after(&self.logs, &log, relay_height).await?);
                held_of_topic.insert(log, height);
            }
            if !missing_of_topic.is_empty() {
                missing.insert(*topic, missing_of_topic);
            }
            held.insert(*topic, held_of_topic);
        }
        if !missing.is_empty() {
            self.relay.store(missing).await?;
            anything_came_or_went = true;
        }
        Ok(Exchanged {
            held,
            anything_came_or_went,
        })
    }

    /// Asks the relay again soon while operations come or go, and less and
    /// less often while none do. A nudge, which is this device publishing
    /// or opening a topic, asks at once.
    async fn run(self, wake: Arc<Notify>) {
        let mut wait = SHORTEST_WAIT;
        loop {
            let importers: BTreeMap<Topic, Arc<dyn Imports>> = locked(&self.importers)
                .iter()
                .map(|(topic, importer)| (*topic, importer.clone()))
                .collect();
            let anything_came_or_went = match self.exchange(&importers).await {
                Ok(exchanged) => {
                    self.held.send_replace(exchanged.held);
                    exchanged.anything_came_or_went
                }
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
            let nudged = tokio::time::timeout(wait, wake.notified()).await.is_ok();
            if nudged {
                wait = SHORTEST_WAIT;
            }
        }
    }
}

impl ToolNode {
    /// Whether the relay holds all this device published in the tool, and
    /// with it the blobs it names. False without a relay.
    pub async fn relay_has_all_ours(&self) -> Result<bool, ToolNodeError> {
        match &self.relay {
            Some(relay) => relay.holds_all_of(self.credentials.verifying_key()).await,
            None => Ok(false),
        }
    }

    /// Closes once the relay holds all this device published, so whoever the
    /// tool is shared with gets it even if the person left right away; after
    /// `limit`, closes anyway and the rest goes next time.
    pub async fn close_once_delivered(&self, limit: Duration) {
        self.nudge_relay();
        let deadline = tokio::time::Instant::now() + limit;
        while tokio::time::Instant::now() < deadline {
            match self.relay_has_all_ours().await {
                Ok(true) => break,
                Ok(false) => tokio::time::sleep(Duration::from_millis(200)).await,
                Err(error) => {
                    eprintln!("{error}");
                    break;
                }
            }
        }
        self.close().await;
    }

    pub(crate) fn nudge_relay(&self) {
        if let Some(relay) = &self.relay {
            relay.nudge();
        }
    }

    /// Hands every blob of the bundle to the relay. Refused without a relay.
    pub async fn upload_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        let relays = self
            .relays
            .as_ref()
            .ok_or_else(|| ToolNodeError::Relay("there is no relay".to_string()))?;
        for hash in self.blobs().bundle_blobs(bundle).await {
            upload_blob(self.blobs(), relays.blobs.as_ref(), hash)
                .await
                .map_err(|error| ToolNodeError::Relay(error.to_string()))?;
        }
        Ok(())
    }
}

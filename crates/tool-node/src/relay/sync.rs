//! Keeping each open topic in step with the relay: taking in what it has
//! beyond this device, and handing it what this device has beyond it.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use futures::TryStreamExt;
use p2panda::{
    Topic, VerifyingKey,
    operation::{LogId, Operation},
    spaces::application_log_id,
    streams::StreamPublisher,
};
use p2panda_core::SeqNum;
use p2panda_store::{SqliteStore, logs::LogStore, topics::TopicStore};
use tokio::{
    sync::{Notify, watch},
    task::AbortHandle,
};
use tool::{BundleHash, TopicId};

use super::{AuthorLog, Heights, RelayedOperation, Relays, upload_blob};
use crate::{Blobs, Envelope, ToolNode, ToolNodeError, ToolStore, blobs::iroh_hash, peers::Peers};

const POLL_EVERY: Duration = Duration::from_secs(2);
const MAX_WAIT_AFTER_ERRORS: Duration = Duration::from_secs(30);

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

/// What syncing any topic with the relay needs.
#[derive(Clone)]
pub(crate) struct RelaySync {
    pub relays: Relays,
    pub peers: Option<Arc<Peers>>,
    pub logs: SqliteStore,
    pub store: ToolStore,
    pub blobs: Blobs,
}

impl RelaySync {
    /// Keeps the topic in step with the relay until the task it gives is
    /// aborted. What arrives goes in through `importer`.
    pub(crate) fn start(&self, topic: Topic, importer: StreamPublisher<Envelope>) -> RelayedTopic {
        let (held_sender, held) = watch::channel(None);
        let wake = Arc::new(Notify::new());
        let sync = TopicSync {
            relays: self.relays.clone(),
            peers: self.peers.clone(),
            logs: self.logs.clone(),
            store: self.store.clone(),
            blobs: self.blobs.clone(),
            topic,
            importer,
            held: held_sender,
        };
        let task = tokio::spawn(sync.run(wake.clone())).abort_handle();
        RelayedTopic { wake, held, task }
    }
}

/// One topic kept in step with the relay while it is open.
pub(crate) struct RelayedTopic {
    pub wake: Arc<Notify>,
    /// What the relay held when last asked, `None` before it answered once.
    held: watch::Receiver<Option<Heights>>,
    pub task: AbortHandle,
}

impl RelayedTopic {
    /// Whether the relay holds everything `author` wrote in the topic.
    pub(crate) async fn holds_all_of(
        &self,
        logs: &SqliteStore,
        topic: &Topic,
        author: VerifyingKey,
    ) -> Result<bool, ToolNodeError> {
        let Some(held) = self.held.borrow().clone() else {
            return Ok(false);
        };
        let mine = our_heights(logs, topic)
            .await
            .map_err(|error| ToolNodeError::Relay(error.to_string()))?;
        Ok(mine
            .into_iter()
            .filter(|(log, _)| log.author == author)
            .all(|(log, height)| held.get(&log).is_some_and(|held| *held >= height)))
    }
}

struct TopicSync {
    relays: Relays,
    peers: Option<Arc<Peers>>,
    logs: SqliteStore,
    store: ToolStore,
    blobs: Blobs,
    topic: Topic,
    importer: StreamPublisher<Envelope>,
    held: watch::Sender<Option<Heights>>,
}

impl TopicSync {
    /// Takes in what the relay has beyond this device, then hands it what this
    /// device has beyond the relay. Ours are read before what arrives is
    /// taken in, so what arrived counts by what came, not by the store.
    async fn round(&self) -> Result<(), anyhow::Error> {
        let mut ours = our_heights(&self.logs, &self.topic).await?;
        let theirs = loop {
            let synced = self.relays.operations.sync(&self.topic, &ours).await?;
            if synced.operations.is_empty() {
                break synced.heights;
            }
            for operation in &synced.operations {
                let height = ours.entry(operation.log()).or_default();
                *height = (*height).max(operation.seq());
                // Whoever wrote in the topic may be online now.
                if let Some(peers) = &self.peers {
                    peers.meet(operation.header.verifying_key).await;
                }
            }
            // p2panda checks what arrives and drops what it already has.
            let operations = synced.operations.into_iter().map(Operation::from);
            self.importer
                .import(futures::stream::iter(operations))
                .await
                .map_err(|error| anyhow::anyhow!("{error}"))?;
        };
        let mine = our_heights(&self.logs, &self.topic).await?;
        let mut missing = Vec::new();
        let mut held = theirs.clone();
        for (log, height) in mine {
            let relay_height = theirs.get(&log).copied();
            if relay_height.is_some_and(|relay_height| relay_height >= height) {
                continue;
            }
            // Whoever finds an operation on the relay finds its blobs there.
            self.upload_blobs_named(&log, relay_height.map_or(0, |height| height + 1))
                .await?;
            missing.extend(operations_after(&self.logs, &log, relay_height).await?);
            held.insert(log, height);
        }
        if !missing.is_empty() {
            self.relays.operations.store(&self.topic, missing).await?;
        }
        self.held.send_replace(Some(held));
        Ok(())
    }

    /// Hands the relay the blobs the log's operations from `from` on name,
    /// those this device has. A version names its bundle, and with it every
    /// blob the bundle is made of.
    async fn upload_blobs_named(&self, log: &AuthorLog, from: SeqNum) -> Result<(), anyhow::Error> {
        // A space's control messages are in logs of their own, which name no
        // blobs.
        let is_application_log = LogId::from_topic(self.topic) == log.log_id
            || application_log_id((*self.topic.as_bytes()).into()) == log.log_id;
        if !is_application_log {
            return Ok(());
        }
        let topic_id = TopicId::from(*self.topic.as_bytes());
        let is_versions = topic_id == self.store.tool().versions_topic_id();
        let named = self
            .store
            .blobs_in_log(&topic_id, &log.author.to_hex(), u64::from(from))?;
        for blob in named.into_iter().flat_map(|(_, blobs)| blobs) {
            let hashes = if is_versions {
                self.blobs
                    .bundle_blobs(BundleHash::from(*blob.as_bytes()))
                    .await
            } else {
                vec![iroh_hash(blob)]
            };
            for hash in hashes {
                if self.blobs.has(hash).await {
                    upload_blob(&self.blobs, self.relays.blobs.as_ref(), hash).await?;
                }
            }
        }
        Ok(())
    }

    async fn run(self, wake: Arc<Notify>) {
        let mut wait = POLL_EVERY;
        loop {
            match self.round().await {
                Ok(()) => wait = POLL_EVERY,
                Err(error) => {
                    eprintln!("Could not sync {} with the relay: {error}", self.topic);
                    wait = (wait * 2).min(MAX_WAIT_AFTER_ERRORS);
                }
            }
            let _ = tokio::time::timeout(wait, wake.notified()).await;
        }
    }
}

impl ToolNode {
    /// Whether the relay holds all this device published in the tool, and
    /// with it the blobs it names. False without a relay.
    pub async fn relay_has_all_ours(&self) -> Result<bool, ToolNodeError> {
        if self.relays.is_none() {
            return Ok(false);
        }
        self.topics
            .relay_holds_all_of(self.credentials.verifying_key())
            .await
    }

    /// Closes once the relay holds all this device published, so whoever the
    /// tool is shared with gets it even if the person left right away; after
    /// `limit`, closes anyway and the rest goes next time.
    pub async fn close_once_delivered(&self, limit: Duration) {
        self.topics.nudge_relay(None).await;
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

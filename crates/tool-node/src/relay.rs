//! The relay: somewhere always reachable that keeps every topic's logs and
//! the blobs they name, so devices that are never online at the same time
//! still catch up. The app hands the node one; the node only knows these
//! traits. It checks nothing: every device checks what it takes in.

use std::{collections::BTreeMap, fmt, str::FromStr, sync::Arc, time::Duration};

use bytes::Bytes;
use futures::TryStreamExt;
use iroh_blobs::{Hash as IrohHash, protocol::ChunkRanges};
use p2panda::{
    Hash, Topic, VerifyingKey,
    operation::{Header, LogId, Operation},
    spaces::application_log_id,
    streams::StreamPublisher,
};
use p2panda_core::{Body, SeqNum};
use p2panda_store::{SqliteStore, logs::LogStore, topics::TopicStore};
use tokio::sync::{Notify, watch};
use tool::{BlobHash, BundleHash, TopicId};

use crate::{
    Blobs, ToolNode, ToolNodeError, ToolStore,
    blobs::{MAX_BLOB_BYTES, blob_hash, iroh_hash},
    peers::Peers,
    processors::Envelope,
};

const POLL_EVERY: Duration = Duration::from_secs(2);
const MAX_WAIT_AFTER_ERRORS: Duration = Duration::from_secs(30);

/// One author's log, written `<author>.<log id>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AuthorLog {
    pub author: VerifyingKey,
    pub log_id: LogId,
}

const SEPARATOR: char = '.';

impl fmt::Display for AuthorLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let log_id: String = self
            .log_id
            .as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        write!(f, "{}{SEPARATOR}{log_id}", self.author.to_hex())
    }
}

impl FromStr for AuthorLog {
    type Err = anyhow::Error;

    fn from_str(key: &str) -> Result<Self, Self::Err> {
        let (author, log_id) = key
            .split_once(SEPARATOR)
            .ok_or_else(|| anyhow::anyhow!("a log key has no '{SEPARATOR}': {key}"))?;
        Ok(AuthorLog {
            author: author.parse()?,
            log_id: LogId::from(log_id.parse::<Hash>()?),
        })
    }
}

/// The highest sequence number held of each log.
pub type Heights = BTreeMap<AuthorLog, SeqNum>;

/// An operation as a relay keeps it: the header exactly as it was signed, and
/// the body.
#[derive(Clone, Debug)]
pub struct RelayedOperation {
    pub header: Header,
    pub body: Option<Body>,
}

impl RelayedOperation {
    pub fn from_bytes(header: &[u8], body: Option<&[u8]>) -> Result<Self, anyhow::Error> {
        Ok(RelayedOperation {
            header: Header::decode(header)?,
            body: body.map(Body::from_bytes),
        })
    }

    /// p2panda only encodes a header through its own codec, so that it always
    /// turns back into the exact bytes it was signed over.
    pub fn header_bytes(&self) -> Vec<u8> {
        self.header.encode()
    }

    pub fn body_bytes(&self) -> Option<Vec<u8>> {
        self.body.as_ref().map(Body::to_bytes)
    }

    pub fn log(&self) -> AuthorLog {
        AuthorLog {
            author: self.header.verifying_key,
            log_id: self.header.extensions.log_id(),
        }
    }

    pub fn seq(&self) -> SeqNum {
        self.header.seq_num
    }
}

impl From<RelayedOperation> for Operation {
    fn from(operation: RelayedOperation) -> Self {
        Operation {
            hash: operation.header.hash(),
            header: operation.header,
            body: operation.body,
        }
    }
}

pub struct Synced {
    pub heights: Heights,
    /// Ordered by log, then sequence number. May be only the first of them: the
    /// node asks again from where they end.
    pub operations: Vec<RelayedOperation>,
}

/// Where every topic's logs are kept.
#[async_trait::async_trait]
pub trait OperationRelay: Send + Sync + 'static {
    /// The relay's heights for every log in the topic, and what it holds above
    /// `ours`: logs missing from `ours` come whole.
    async fn sync(&self, topic: &Topic, ours: &Heights) -> Result<Synced, anyhow::Error>;

    /// Keeps the operations; what the relay holds already stays as it is.
    async fn store(
        &self,
        topic: &Topic,
        operations: Vec<RelayedOperation>,
    ) -> Result<(), anyhow::Error>;
}

/// Where blobs are kept, each in its verified streaming (BAO) encoding: the
/// size, the tree and the data, which the node checks against the hash as it
/// takes it in.
#[async_trait::async_trait]
pub trait BlobRelay: Send + Sync + 'static {
    /// The blob's size, read from the front of its encoding, if the relay has
    /// it.
    async fn size(&self, blob: &BlobHash) -> Result<Option<u64>, anyhow::Error>;

    /// The blob's encoding, if the relay has it. Refuses more than
    /// `max_encoded` bytes.
    async fn get(&self, blob: &BlobHash, max_encoded: u64) -> Result<Option<Bytes>, anyhow::Error>;

    /// Keeps the blob's encoding; one the relay has stays as it is.
    async fn put(&self, blob: &BlobHash, encoded: Bytes) -> Result<(), anyhow::Error>;
}

/// The relay the app hands a node.
#[derive(Clone)]
pub struct Relays {
    pub operations: Arc<dyn OperationRelay>,
    pub blobs: Arc<dyn BlobRelay>,
}

/// How long a blob of `size` bytes is encoded: its size, then a pair of
/// hashes for every 16 KiB chunk group, then the data.
pub fn encoded_length(size: u64) -> u64 {
    8 + size + size.div_ceil(16 * 1024) * 64
}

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

/// Takes the blob from the relay into `blobs`, asking its size first, so
/// nobody can fill this device, and checking every chunk against the hash.
pub(crate) async fn download_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), Missed> {
    let failed = |error: anyhow::Error| Missed::Failed(error.to_string());
    let blob = blob_hash(hash);
    let Some(size) = relay.size(&blob).await.map_err(failed)? else {
        return Err(Missed::Failed("the relay does not have it".to_string()));
    };
    if size > MAX_BLOB_BYTES {
        return Err(Missed::TooLarge(size));
    }
    let Some(encoded) = relay
        .get(&blob, encoded_length(size))
        .await
        .map_err(failed)?
    else {
        return Err(Missed::Failed("the relay does not have it".to_string()));
    };
    blobs
        .store()
        .import_bao_bytes(hash, ChunkRanges::all(), encoded)
        .await
        .map_err(|error| Missed::Failed(format!("it does not match its hash: {error}")))
}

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

/// One topic kept in step with the relay while the node runs.
pub(crate) struct RelayedTopic {
    wake: Arc<Notify>,
    /// What the relay held when last asked, `None` before it answered once.
    held: watch::Receiver<Option<Heights>>,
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
    /// Keeps the topic in step with the relay, if there is one, until the node
    /// closes. What arrives goes in through `importer`.
    pub(crate) async fn relay_topic(&self, topic: Topic, importer: StreamPublisher<Envelope>) {
        let Some(relays) = self.relays.clone() else {
            return;
        };
        let (held_sender, held) = watch::channel(None);
        let wake = Arc::new(Notify::new());
        let sync = TopicSync {
            relays,
            peers: self.peers.clone(),
            logs: self.logs.clone(),
            store: self.store.clone(),
            blobs: self.blobs().clone(),
            topic,
            importer,
            held: held_sender,
        };
        self.tasks
            .lock()
            .await
            .push(tokio::spawn(sync.run(wake.clone())));
        self.relayed
            .lock()
            .await
            .insert(topic, RelayedTopic { wake, held });
    }

    /// Whether the relay holds all this device published in the tool, and
    /// with it the blobs it names. False without a relay.
    pub async fn relay_has_all_ours(&self) -> Result<bool, ToolNodeError> {
        if self.relays.is_none() {
            return Ok(false);
        }
        let ours = self.credentials.verifying_key();
        let relayed = self.relayed.lock().await;
        for (topic, relayed) in relayed.iter() {
            let Some(held) = relayed.held.borrow().clone() else {
                return Ok(false);
            };
            let mine = our_heights(&self.logs, topic)
                .await
                .map_err(|error| ToolNodeError::Relay(error.to_string()))?;
            let delivered = mine
                .into_iter()
                .filter(|(log, _)| log.author == ours)
                .all(|(log, height)| held.get(&log).is_some_and(|held| *held >= height));
            if !delivered {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Closes once the relay holds all this device published, so whoever the
    /// tool is shared with gets it even if the person left right away; after
    /// `limit`, closes anyway and the rest goes next time.
    pub async fn close_once_delivered(&self, limit: Duration) {
        self.nudge_relay(None).await;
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

    /// Syncs the topic, or every topic, without waiting for the next round.
    pub(crate) async fn nudge_relay(&self, topic: Option<&Topic>) {
        for (relayed_topic, relayed) in self.relayed.lock().await.iter() {
            if topic.is_none_or(|topic| topic == relayed_topic) {
                relayed.wake.notify_one();
            }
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

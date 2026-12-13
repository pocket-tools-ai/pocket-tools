//! A tool's node and Dash Chat's mailboxes: the operations it leaves there,
//! how logs are named on the mailbox, where it reads them from, and how it
//! reaches mailboxes and hands them what it published.

use std::{collections::BTreeMap, fmt, str::FromStr, sync::Arc, time::Duration};

use futures::TryStreamExt;
use mailbox_client::{
    BlobReader, MailboxClient, MailboxItem, MailboxKey, SeqNum, UnfetchedBlobTracker,
    backends::toy::ToyMailboxClient, store::MailboxStore,
};
use p2panda::{
    Credentials, Hash, Topic, VerifyingKey,
    operation::{Header, LogId, Operation},
    spaces::application_log_id,
    streams::StreamPublisher,
};
use serde_json::Value;
use tokio_stream::{StreamExt, wrappers::ReceiverStream};

use crate::{
    Blobs, ToolMailboxes, ToolNode, ToolNodeError, blob_sync::BlobSync, blobs::iroh_hash,
    p2panda_topic, processors::Envelope,
};
use p2panda_core::Body;
use p2panda_store::{SqliteStore, logs::LogStore, topics::TopicStore};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An operation as it travels through a mailbox. The topic only appears hashed
/// in the header, so it travels beside it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MailboxOperation {
    pub topic: Topic,
    #[serde(with = "header_bytes")]
    pub header: Header,
    pub body: Option<Body>,
}

impl MailboxItem for MailboxOperation {
    type Hash = Hash;
    type Log = AuthorLog;
    type Topic = Topic;

    fn seq_num(&self) -> SeqNum {
        self.header.seq_num
    }

    fn hash(&self) -> Hash {
        self.header.hash()
    }

    fn log(&self) -> AuthorLog {
        AuthorLog {
            author: self.header.verifying_key,
            log_id: self.header.extensions.log_id(),
        }
    }

    fn topic(&self) -> Topic {
        self.topic
    }
}

impl From<MailboxOperation> for Operation {
    fn from(operation: MailboxOperation) -> Self {
        Operation {
            hash: operation.header.hash(),
            header: operation.header,
            body: operation.body,
        }
    }
}

/// One author's log, written `<author>.<log id>` on the mailbox and the push
/// server, as Dash Chat writes it.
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

impl MailboxKey for AuthorLog {
    fn to_mailbox_key(&self) -> String {
        self.to_string()
    }

    fn from_mailbox_key(key: &str) -> Result<Self, anyhow::Error> {
        key.parse()
    }
}

impl Serialize for AuthorLog {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for AuthorLog {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Where the mailboxes read what this device holds: the tool's p2panda store,
/// and which blobs each operation names.
#[derive(Clone)]
pub struct ToolMailboxStore {
    pub store: SqliteStore,
    pub tool_store: crate::ToolStore,
    pub blobs: Blobs,
}

#[async_trait::async_trait]
impl MailboxStore<MailboxOperation> for ToolMailboxStore {
    async fn get_log(
        &self,
        log: &AuthorLog,
        topic: &Topic,
        from: SeqNum,
    ) -> Result<Option<Vec<MailboxOperation>>, anyhow::Error> {
        let heights = self
            .store
            .get_log_heights(&log.author, std::slice::from_ref(&log.log_id))
            .await?;
        if heights.is_none() {
            return Ok(None);
        }
        let operations: Vec<Operation> = self
            .store
            .log_entries(&log.author, &log.log_id, from.checked_sub(1), None)?
            .map_err(anyhow::Error::from)
            .and_then(|entry| async move { Ok(Operation::try_from(entry.entry)?) })
            .try_collect()
            .await?;
        Ok(Some(
            operations
                .into_iter()
                .map(|operation| MailboxOperation {
                    topic: *topic,
                    header: operation.header,
                    body: operation.body,
                })
                .collect(),
        ))
    }

    /// Read from the tool's store, where every operation is already open:
    /// one in a private topic is only readable there. A version names its
    /// bundle, and with it every blob the bundle is made of.
    async fn get_log_blob_hashes(
        &self,
        log: &AuthorLog,
        topic: &Topic,
        from: SeqNum,
    ) -> Result<Option<Vec<(SeqNum, Vec<iroh_blobs::Hash>)>>, anyhow::Error> {
        if !is_application_log(topic, log) {
            return Ok(None);
        }
        let topic_id = tool::TopicId::from(*topic.as_bytes());
        let is_versions = topic_id == self.tool_store.tool().versions_topic_id();
        let named =
            self.tool_store
                .blobs_in_log(&topic_id, &log.author.to_hex(), u64::from(from))?;
        if named.is_empty() {
            return Ok(None);
        }
        let mut hashes = Vec::new();
        for (seq, blobs) in named {
            let mut all = Vec::new();
            for blob in blobs {
                if is_versions {
                    let bundle = tool::BundleHash::from(*blob.as_bytes());
                    all.extend(self.blobs.bundle_blobs(bundle).await);
                } else {
                    all.push(iroh_hash(blob));
                }
            }
            hashes.push((SeqNum::try_from(seq)?, all));
        }
        Ok(Some(hashes))
    }

    async fn get_log_heights(
        &self,
        topic: &Topic,
    ) -> Result<Vec<(AuthorLog, SeqNum)>, anyhow::Error> {
        let logs: BTreeMap<VerifyingKey, Vec<LogId>> = self.store.resolve(topic).await?;
        let mut heights = Vec::new();
        for (author, log_ids) in logs {
            let Some(log_heights) = self.store.get_log_heights(&author, &log_ids).await? else {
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
}

/// p2panda only encodes a header through its own codec, so that it always
/// turns back into the exact bytes it was signed over.
mod header_bytes {
    use p2panda::operation::Header;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(header: &Header, serializer: S) -> Result<S::Ok, S::Error> {
        serde_bytes::ByteBuf::from(header.encode()).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Header, D::Error> {
        let bytes = serde_bytes::ByteBuf::deserialize(deserializer)?;
        Header::decode(&bytes).map_err(serde::de::Error::custom)
    }
}

impl ToolNode {
    /// From now on, also catch up through this mailbox and leave what this
    /// device publishes there.
    pub async fn add_mailbox(&self, mailbox: impl MailboxClient<MailboxOperation>) {
        self.mailboxes.register(mailbox).await;
        self.mailboxes.request_sync(None).await;
    }

    /// From now on, catch up through the mailbox server at `url` (one of Dash
    /// Chat's) and leave what this device publishes there. A mailbox can fail
    /// to answer right as the node starts, while its network settles, so this
    /// keeps trying until the node closes.
    pub async fn connect_mailbox(&self, url: &str) {
        let mailboxes = self.mailboxes.clone();
        let credentials = self.credentials.clone();
        let blob_sync = self.blob_sync.clone();
        let url = url.to_string();
        let connecting = tokio::spawn(async move {
            let mut wait = Duration::from_millis(500);
            while let Err(error) = reach_mailbox(&mailboxes, &credentials, &blob_sync, &url).await {
                eprintln!("{error}; trying again in {wait:?}");
                tokio::time::sleep(wait).await;
                wait = (wait * 2).min(Duration::from_secs(30));
            }
        });
        self.tasks.lock().await.push(connecting);
    }

    pub(crate) async fn take_in_from_mailboxes(
        &self,
        topic: p2panda::Topic,
        importer: StreamPublisher<Envelope>,
    ) -> Result<(), ToolNodeError> {
        let from_mailboxes = self
            .mailboxes
            .subscribe(topic)
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        if let Some(from_mailboxes) = from_mailboxes {
            // p2panda checks what arrives and drops what it already has.
            let operations = ReceiverStream::new(from_mailboxes).map(Operation::from);
            self.tasks.lock().await.push(tokio::spawn(async move {
                if let Err(error) = importer.import(operations).await {
                    eprintln!("Could not take in operations from mailboxes: {error}");
                }
            }));
        }
        self.mailboxes.request_sync(Some(topic)).await;
        Ok(())
    }

    /// Whether every mailbox this node reaches holds all this device published
    /// in the tool. False while it reaches none.
    async fn mailboxes_have_all_ours(&self) -> Result<bool, ToolNodeError> {
        let mailboxes = self.mailboxes.active_mailbox_ids().borrow().clone();
        if mailboxes.is_empty() {
            return Ok(false);
        }
        let ours = self.credentials.verifying_key();
        let failed = |error: anyhow::Error| ToolNodeError::Mailbox {
            url: String::new(),
            reason: error.to_string(),
        };
        // The tool's versions count too: without them, nobody else can read
        // or write the rest.
        let topics = std::iter::once(self.store.versions_topic()).chain(self.store.topics()?);
        for topic in topics {
            let topic = p2panda_topic(&topic.id);
            let heights = self
                .published
                .get_log_heights(&topic)
                .await
                .map_err(failed)?;
            for (log, height) in heights.into_iter().filter(|(log, _)| log.author == ours) {
                let held = self
                    .mailboxes
                    .operation_tracker()
                    .get_synced_for_log(&topic, &log)
                    .await
                    .map_err(failed)?;
                if mailboxes
                    .iter()
                    .any(|mailbox| held.get(mailbox).is_none_or(|seq| *seq < height))
                {
                    return Ok(false);
                }
            }
        }
        // And the blobs they name, which the mailboxes' blob sync hands over
        // after the operations.
        for mailbox in &mailboxes {
            let tracker = self.mailboxes.blob_tracker();
            if !tracker.unfetched(mailbox).await.map_err(failed)?.is_empty() {
                return Ok(false);
            }
            let blob_heights = tracker
                .get_all_blob_heights_for_mailbox(mailbox)
                .await
                .map_err(failed)?;
            for topic in std::iter::once(self.store.versions_topic()).chain(self.store.topics()?) {
                let topic = p2panda_topic(&topic.id);
                let heights = self
                    .published
                    .get_log_heights(&topic)
                    .await
                    .map_err(failed)?;
                for (log, height) in heights {
                    let names_blobs = log.author == ours
                        && is_application_log(&topic, &log)
                        && self
                            .store
                            .blobs_in_log(
                                &tool::TopicId::from(*topic.as_bytes()),
                                &ours.to_hex(),
                                0,
                            )?
                            .iter()
                            .any(|(_, blobs)| !blobs.is_empty());
                    let confirmed = blob_heights.get(&topic).and_then(|logs| logs.get(&log));
                    if names_blobs && confirmed.is_none_or(|seq| *seq < height) {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }

    /// Closes once the mailboxes hold all this device published, so whoever
    /// the tool is shared with gets it even if the person left right away;
    /// after `limit`, closes anyway and the rest goes next time.
    pub async fn close_once_delivered(&self, limit: Duration) {
        let deadline = tokio::time::Instant::now() + limit;
        while tokio::time::Instant::now() < deadline {
            match self.mailboxes_have_all_ours().await {
                Ok(true) => break,
                Ok(false) => {}
                Err(error) => {
                    eprintln!("{error}");
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        self.close().await;
    }
}

async fn reach_mailbox(
    mailboxes: &ToolMailboxes,
    credentials: &Credentials,
    blob_sync: &BlobSync,
    url: &str,
) -> Result<(), ToolNodeError> {
    let unreachable = |reason: String| ToolNodeError::Mailbox {
        url: url.to_string(),
        reason,
    };
    let health: Value = mailbox_client::HTTP_CLIENT
        .get(format!("{}/health", url.trim_end_matches('/')))
        .send()
        .await
        .map_err(|error| unreachable(error.to_string()))?
        .error_for_status()
        .map_err(|error| unreachable(error.to_string()))?
        .json()
        .await
        .map_err(|error| unreachable(error.to_string()))?;
    let mailbox_id = health["endpoint_id"]
        .as_str()
        .ok_or_else(|| unreachable("its health answer has no endpoint_id".to_string()))?;
    let our_endpoint = iroh::EndpointId::from_bytes(credentials.verifying_key().as_bytes())
        .map_err(|error| unreachable(error.to_string()))?;
    let mailbox_addr: iroh::EndpointAddr = serde_json::from_value(health["endpoint_addr"].clone())
        .map_err(|error| unreachable(format!("its health answer has no address: {error}")))?;
    blob_sync.reach_mailbox(mailbox_addr);
    let tracker: Arc<dyn UnfetchedBlobTracker> = mailboxes.blob_tracker().clone();
    let client = ToyMailboxClient::new(
        mailbox_id.to_string(),
        url,
        our_endpoint,
        tracker,
        mailboxes.upload_tracker(),
    )
    .with_blob_reader(Arc::new(BlobsReader(blob_sync.blobs.clone())))
    .with_blob_pusher(Some(blob_sync.pusher()));
    mailboxes.register(client).await;
    mailboxes.request_sync(None).await;
    Ok(())
}

/// Whether the log holds the topic's operations: a space's control messages
/// are in logs of their own, which name no blobs.
fn is_application_log(topic: &Topic, log: &AuthorLog) -> bool {
    LogId::from_topic(*topic) == log.log_id
        || application_log_id((*topic.as_bytes()).into()) == log.log_id
}

/// The mailboxes read the bytes they lack from this device's blobs.
pub(crate) struct BlobsReader(pub Blobs);

#[async_trait::async_trait]
impl BlobReader for BlobsReader {
    async fn read_blob(&self, hash: iroh_blobs::Hash) -> anyhow::Result<bytes::Bytes> {
        Ok(self.0.store().get_bytes(hash).await?)
    }

    async fn has_blob(&self, hash: iroh_blobs::Hash) -> bool {
        self.0.has(hash).await
    }
}

/// A mailbox fetches in its own network, which a tool's node is not in: it
/// can't fetch from the device as a backstop, so this device pushes and
/// uploads, and has nothing to tell it first.
pub(crate) struct NoBackstop;

#[async_trait::async_trait]
impl mailboxes_manager::BlobSource for NoBackstop {
    async fn prepare_upload_to(&self, _url: &str) {}
}

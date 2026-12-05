mod database;
mod error;
mod mailbox;
mod notification;
mod op;
pub mod processors;
mod tool_store;
mod topic;

pub use database::{Database, DatabaseError, StoredOp};
pub use error::{NodeError, Rejection};
pub use notification::{BlobIcon, Conversation, LargeIcon, LetterTile, Notification};
pub use op::{Op, Status};
pub use p2panda::Credentials;
pub use tool_store::ToolStore;
pub use topic::Topic;

use std::{
    collections::HashMap,
    path::Path,
    str::FromStr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use mailbox_client::{
    MailboxClient, MailboxesConfig, NoopUnfetchedBlobTracker, backends::toy::ToyMailboxClient,
    store::MailboxStore,
};
use mailboxes_manager::Mailboxes;
use p2panda::{
    network::MdnsDiscoveryMode,
    node::AckPolicy,
    operation::{LogId, Operation},
    streams::{StreamEvent, StreamFrom, StreamPublisher, StreamSubscription},
};
use p2panda_store::SqliteStore;
use serde_json::Value;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::{sync::Mutex, task::JoinHandle};
use tokio_stream::{StreamExt, wrappers::ReceiverStream};

use processors::Envelope;
use tool::ToolFiles;

use sandbox::Sandbox;
use schema::SchemaValidator;

use mailbox::ToolMailboxStore;
pub use mailbox::{AuthorLog, MailboxOperation};

const DATA_DATABASE: &str = "data.db";
const NETWORK_DATABASE: &str = "network.db";
const MAILBOXES_DATABASE: &str = "mailboxes.db";

#[derive(thiserror::Error, Debug)]
pub enum ToolNodeError {
    #[error("the tool's node could not start: {0}")]
    Spawn(String),
    #[error("the tool's database could not be opened: {0}")]
    Database(String),
    #[error("the operation could not be published: {0}")]
    Publish(String),
    #[error("the mailbox at {url} could not be reached: {reason}")]
    Mailbox { url: String, reason: String },
    #[error(transparent)]
    Node(#[from] NodeError),
}

type ToolMailboxes = Mailboxes<MailboxOperation, ToolMailboxStore>;

/// Everything one tool has on this device, running while the tool is open:
/// its data and rules, its p2panda node and its mailboxes, all in the tool's
/// folder. Everything it receives, from peers or mailboxes, goes through the
/// tool's rules before anyone sees it.
pub struct ToolNode {
    p2panda: p2panda::Node,
    mailboxes: ToolMailboxes,
    data: ToolStore,
    credentials: Credentials,
    publishers: Mutex<HashMap<String, StreamPublisher<Envelope>>>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
    published: ToolMailboxStore,
    wants_mailbox: AtomicBool,
}

fn p2panda_topic(topic_ref: &str) -> Result<p2panda::Topic, NodeError> {
    let bytes = blake3::Hash::from_hex(topic_ref)
        .map_err(|_| NodeError::UnknownTopic(topic_ref.to_string()))?;
    Ok(p2panda::Topic::from(*bytes.as_bytes()))
}

fn open_store(
    tool: Arc<ToolFiles>,
    schema_validator: Arc<dyn SchemaValidator + Send + Sync>,
    sandbox: Arc<dyn Sandbox + Send + Sync>,
    dir: &Path,
    database_key: &[u8; 32],
) -> Result<ToolStore, ToolNodeError> {
    let database = Database::open(&dir.join(DATA_DATABASE), database_key)
        .map_err(|error| ToolNodeError::Database(error.to_string()))?;
    Ok(ToolStore::new(tool, database, schema_validator, sandbox))
}

/// Opens a database p2panda keeps its operations in, encrypted with `key`.
pub async fn open_p2panda_database(
    path: &Path,
    key: &[u8; 32],
) -> Result<sqlx::SqlitePool, ToolNodeError> {
    let key_hex: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
    let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
        .map_err(|error| ToolNodeError::Database(error.to_string()))?
        .create_if_missing(true)
        // Plain text sits in here too, so the file is encrypted like ours.
        .pragma("key", format!("\"x'{key_hex}'\""))
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await
        .map_err(|error| ToolNodeError::Database(error.to_string()))?;
    p2panda_store::sqlite::run_pending_migrations(&pool)
        .await
        .map_err(|error| ToolNodeError::Database(error.to_string()))?;
    Ok(pool)
}

impl ToolNode {
    /// Opens the tool's node and looks for others in its network. `dir` holds
    /// this tool's databases, all encrypted with `database_key`.
    pub async fn open(
        tool: Arc<ToolFiles>,
        schema_validator: Arc<dyn SchemaValidator + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
        credentials: Credentials,
        dir: &Path,
        database_key: &[u8; 32],
    ) -> Result<Self, ToolNodeError> {
        let data = open_store(tool, schema_validator, sandbox, dir, database_key)?;
        let pool = open_p2panda_database(&dir.join(NETWORK_DATABASE), database_key).await?;
        let builder = p2panda::Node::builder()
            .network_id(*data.tool().network_id().as_bytes())
            .credentials(credentials.clone())
            .database_pool(pool.clone())
            .mdns_mode(MdnsDiscoveryMode::Active)
            // An operation counts as handled once it went through the tool's
            // rules, not as soon as p2panda hands it over.
            .ack_policy(AckPolicy::Explicit);
        Self::spawn(builder, pool, dir, data, credentials).await
    }

    async fn spawn(
        builder: p2panda::NodeBuilder,
        pool: sqlx::SqlitePool,
        dir: &Path,
        data: ToolStore,
        credentials: Credentials,
    ) -> Result<Self, ToolNodeError> {
        let p2panda = builder
            .spawn()
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let published = ToolMailboxStore {
            store: SqliteStore::from_pool(pool),
        };
        let mailboxes = Mailboxes::spawn_with_db(
            dir.join(MAILBOXES_DATABASE),
            &sqlite_gate::SqliteGate::new(),
            published.clone(),
            MailboxesConfig::default(),
        )
        .await
        .map_err(|error| ToolNodeError::Database(error.to_string()))?;

        let network = ToolNode {
            p2panda,
            mailboxes,
            data,
            credentials,
            publishers: Mutex::new(HashMap::new()),
            tasks: Mutex::new(Vec::new()),
            published,
            wants_mailbox: AtomicBool::new(false),
        };
        for topic in network.data.followed_topics()? {
            network.follow(&topic.topic_ref).await?;
        }
        Ok(network)
    }

    /// This device's author, as it appears on every operation it signs.
    pub fn author(&self) -> String {
        self.credentials.verifying_key().to_hex()
    }

    pub fn data(&self) -> &ToolStore {
        &self.data
    }

    /// From now on, also catch up through this mailbox and leave what this
    /// device publishes there.
    pub async fn add_mailbox(&self, mailbox: impl MailboxClient<MailboxOperation>) {
        self.wants_mailbox.store(true, Ordering::Relaxed);
        self.mailboxes.register(mailbox).await;
        self.mailboxes.request_sync(None).await;
    }

    /// From now on, catch up through the mailbox server at `url` (one of Dash
    /// Chat's) and leave what this device publishes there. A mailbox can fail
    /// to answer right as the node starts, while its network settles, so this
    /// keeps trying until the node closes.
    pub async fn connect_mailbox(&self, url: &str) {
        self.wants_mailbox.store(true, Ordering::Relaxed);
        let mailboxes = self.mailboxes.clone();
        let credentials = self.credentials.clone();
        let url = url.to_string();
        let connecting = tokio::spawn(async move {
            let mut wait = Duration::from_millis(500);
            while let Err(error) = reach_mailbox(&mailboxes, &credentials, &url).await {
                eprintln!("{error}; trying again in {wait:?}");
                tokio::time::sleep(wait).await;
                wait = (wait * 2).min(Duration::from_secs(30));
            }
        });
        self.tasks.lock().await.push(connecting);
    }

    /// Follows the topic of this type and key, the same one on every device.
    pub async fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, ToolNodeError> {
        let topic = self.data.topic(topic_type, key)?;
        self.follow(&topic.topic_ref).await?;
        Ok(topic)
    }

    async fn follow(&self, topic_ref: &str) -> Result<(), ToolNodeError> {
        let mut publishers = self.publishers.lock().await;
        if publishers.contains_key(topic_ref) {
            return Ok(());
        }
        let topic = p2panda_topic(topic_ref)?;
        let (publisher, subscription) = self
            .p2panda
            .stream_from::<Envelope>(topic, StreamFrom::Frontier, None)
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        publishers.insert(topic_ref.to_string(), publisher.clone());
        drop(publishers);

        let mut tasks = self.tasks.lock().await;
        tasks.push(tokio::spawn(take_in(
            self.data.clone(),
            topic_ref.to_string(),
            subscription,
        )));
        let from_mailboxes = self
            .mailboxes
            .subscribe(topic)
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        if let Some(from_mailboxes) = from_mailboxes {
            // p2panda checks what arrives and drops what it already has.
            let operations = ReceiverStream::new(from_mailboxes).map(Operation::from);
            tasks.push(tokio::spawn(async move {
                if let Err(error) = publisher.import(operations).await {
                    eprintln!("Could not take in operations from mailboxes: {error}");
                }
            }));
        }
        self.mailboxes.request_sync(Some(topic)).await;
        Ok(())
    }

    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been taken in here.
    pub async fn publish(
        &self,
        topic_ref: &str,
        op_type: &str,
        payload: Value,
        refs: Vec<String>,
    ) -> Result<String, ToolNodeError> {
        let deps = self
            .data
            .prepare(topic_ref, &self.author(), op_type, &payload, refs)?;
        let envelope = Envelope {
            deps,
            op_type: op_type.to_string(),
            payload,
        };
        let publishers = self.publishers.lock().await;
        let publisher = publishers
            .get(topic_ref)
            .ok_or_else(|| NodeError::UnknownTopic(topic_ref.to_string()))?;
        let published = publisher
            .publish(envelope)
            .await
            .map_err(|error| ToolNodeError::Publish(error.to_string()))?;
        let hash = published.hash().to_hex();
        drop(publishers);
        self.data.wait_until_final(&hash).await;

        let topic = p2panda_topic(topic_ref)?;
        let log = AuthorLog {
            author: self.credentials.verifying_key(),
            log_id: LogId::from_topic(topic),
        };
        self.mailboxes.publish_fast_push(topic, log).await;
        Ok(hash)
    }

    /// Stops following, leaves the mailboxes and closes the connection. The
    /// node itself goes away with the last reference to it.
    /// Whether every mailbox this node reaches holds all this device published
    /// in the tool. Without a mailbox to reach, there is nothing to wait for.
    pub async fn mailboxes_have_all_ours(&self) -> Result<bool, ToolNodeError> {
        if !self.wants_mailbox.load(Ordering::Relaxed) {
            return Ok(true);
        }
        let mailboxes = self.mailboxes.active_mailbox_ids().borrow().clone();
        if mailboxes.is_empty() {
            return Ok(false);
        }
        let ours = self.credentials.verifying_key();
        let failed = |error: anyhow::Error| ToolNodeError::Mailbox {
            url: String::new(),
            reason: error.to_string(),
        };
        for topic in self.data.followed_topics()? {
            let topic = p2panda_topic(&topic.topic_ref)?;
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

    pub async fn close(&self) {
        for task in self.tasks.lock().await.drain(..) {
            task.abort();
        }
        self.mailboxes.close().await;
        for publisher in self.publishers.lock().await.values() {
            let _ = publisher.close().await;
        }
        // Dropping the node leaves its connection open, so close it here.
        if let Ok(endpoint) = self.p2panda.endpoint()
            && let Ok(iroh_endpoint) = endpoint.endpoint().await
        {
            let _ = tokio::time::timeout(Duration::from_secs(3), iroh_endpoint.close()).await;
        }
    }
}

async fn reach_mailbox(
    mailboxes: &ToolMailboxes,
    credentials: &Credentials,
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
    let client = ToyMailboxClient::new(
        mailbox_id.to_string(),
        url,
        our_endpoint,
        std::sync::Arc::new(NoopUnfetchedBlobTracker),
        mailboxes.upload_tracker(),
    );
    mailboxes.register(client).await;
    mailboxes.request_sync(None).await;
    Ok(())
}

/// Hands every operation p2panda delivers for the topic to the tool's rules,
/// then tells p2panda it has been dealt with.
async fn take_in(
    data: ToolStore,
    topic_ref: String,
    mut subscription: StreamSubscription<Envelope>,
) {
    while let Some(event) = subscription.next().await {
        let StreamEvent::Processed { operation, .. } = event else {
            continue;
        };
        let envelope = operation.message().clone();
        let header = &operation.processed().operation.header;
        let op = Op {
            hash: operation.id().to_hex(),
            author: operation.author().to_hex(),
            timestamp: operation.timestamp(),
            op_type: envelope.op_type,
            payload: envelope.payload,
            deps: envelope.deps,
        };
        if let Err(error) = data.receive(&topic_ref, u64::from(header.seq_num), &op) {
            eprintln!("Could not take in {} of {topic_ref}: {error}", op.hash);
            continue;
        }
        if let Err(error) = operation.ack().await {
            eprintln!("Could not acknowledge {}: {error}", op.hash);
        }
    }
}

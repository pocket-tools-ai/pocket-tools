pub mod carried_over;
mod database;
mod ephemeral;
mod error;
mod mailbox;
pub mod processors;
mod space;
mod status;
mod tool_store;
mod topic;
mod updates;
mod versions;

pub use async_trait::async_trait;
pub use carried_over::{CarriedOver, CarriedTopic, MAX_CARRIED_OVER};
pub use database::{Database, DatabaseError, StoredOp};
pub use ephemeral::{EphemeralMessage, MAX_EPHEMERAL_BYTES};
pub use error::{NodeError, Rejection};
pub use p2panda::Credentials;
pub use space::SpaceMember;
pub use status::Status;
pub use tool::Op;
pub use tool::TopicId;
pub use tool::{BlobIcon, Conversation, LargeIcon, LetterTile, Notification};
pub use tool_store::{Log, Prepared, ToolStore};
pub use topic::Topic;
use updates::WRITABLE_PATIENCE;
pub use updates::{Bundles, MAX_UNPACKED_BYTES, Update, published_by_its_author};
pub use versions::{
    CHANGE_REQUEST_OP_TYPE, ChangeRequest, MAX_SUMMARY_CHARS, VERSION_OP_TYPE, Version,
    VersionRejection,
};

use std::{collections::HashMap, path::Path, sync::Arc, time::Duration};

use futures::Stream;
use mailbox_client::MailboxesConfig;
use mailboxes_manager::Mailboxes;
use p2panda::{
    network::MdnsDiscoveryMode,
    node::AckPolicy,
    operation::LogId,
    spaces::application_log_id,
    streams::{StreamEvent, StreamFrom, StreamPublisher},
};
use p2panda_store::SqliteStore;
use serde_json::Value;
use space::PrivateSpace;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::{sync::Mutex, task::JoinHandle};
use tokio_stream::StreamExt;

use processors::Envelope;
use tool::Tool;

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
    #[error("{0}")]
    Space(String),
    #[error("the tool's zip could not be kept or fetched: {0}")]
    Bundles(String),
    #[error(transparent)]
    Node(#[from] NodeError),
}

/// How this device is subscribed to a topic: in the open, or as one of the members of
/// a private space.
enum Subscription {
    Topic(StreamPublisher<Envelope>),
    Space(Arc<PrivateSpace>),
}

fn space_error(error: impl std::fmt::Display) -> ToolNodeError {
    ToolNodeError::Space(error.to_string())
}

type ToolMailboxes = Mailboxes<MailboxOperation, ToolMailboxStore>;

/// Everything one tool has on this device, running while the tool is open:
/// its data and rules, its p2panda node and its mailboxes, all in the tool's
/// folder. Everything it receives, from peers or mailboxes, goes through the
/// tool's rules before anyone sees it.
pub struct ToolNode {
    p2panda: p2panda::Node,
    mailboxes: ToolMailboxes,
    store: ToolStore,
    credentials: Credentials,
    subscriptions: Mutex<HashMap<TopicId, Subscription>>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
    published: ToolMailboxStore,
    pool: sqlx::SqlitePool,
    ephemeral: ephemeral::Ephemeral,
    /// Where the tool's zips are kept and exchanged.
    bundles: Arc<dyn Bundles>,
    /// Versions this device looked at and can't move to.
    refused: std::sync::Mutex<std::collections::HashSet<String>>,
}

fn p2panda_topic(topic_id: &TopicId) -> p2panda::Topic {
    p2panda::Topic::from(*topic_id.as_bytes())
}

fn open_store(tool: Arc<Tool>, dir: &Path) -> Result<ToolStore, ToolNodeError> {
    let database = Database::open(&dir.join(DATA_DATABASE))
        .map_err(|error| ToolNodeError::Database(error.to_string()))?;
    Ok(ToolStore::new(tool, database)?)
}

async fn open_pool(path: &Path) -> Result<sqlx::SqlitePool, ToolNodeError> {
    let database_error = |error: String| ToolNodeError::Database(error);
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await
        .map_err(|error| database_error(error.to_string()))?;
    p2panda_store::sqlite::run_pending_migrations(&pool)
        .await
        .map_err(|error| database_error(error.to_string()))?;
    Ok(pool)
}

/// Dropping a p2panda node leaves its connection open.
pub async fn close_connection(node: &p2panda::Node) {
    if let Ok(endpoint) = node.endpoint()
        && let Ok(iroh_endpoint) = endpoint.endpoint().await
    {
        let _ = tokio::time::timeout(Duration::from_secs(3), iroh_endpoint.close()).await;
    }
}

impl ToolNode {
    /// Opens the tool's node and looks for others in its network. `dir` holds
    /// this tool's databases; the zips of its versions go through `bundles`.
    pub async fn open(
        tool: Arc<Tool>,
        credentials: Credentials,
        bundles: Arc<dyn Bundles>,
        dir: &Path,
    ) -> Result<Self, ToolNodeError> {
        let store = open_store(tool, dir)?;
        // Shared with p2panda so the mailbox store can read its logs.
        let pool = open_pool(&dir.join(NETWORK_DATABASE)).await?;
        let p2panda = p2panda::Node::builder()
            .network_id(*store.tool().network_id().as_bytes())
            .credentials(credentials.clone())
            .database_pool(pool.clone())
            .mdns_mode(MdnsDiscoveryMode::Active)
            // An operation counts as handled once it went through the tool's
            // rules, not as soon as p2panda hands it over.
            .ack_policy(AckPolicy::Explicit)
            .spawn()
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let published = ToolMailboxStore {
            store: SqliteStore::from_pool(pool.clone()),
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
            store,
            credentials,
            subscriptions: Mutex::new(HashMap::new()),
            tasks: Mutex::new(Vec::new()),
            published,
            pool,
            ephemeral: ephemeral::Ephemeral::default(),
            bundles,
            refused: Default::default(),
        };
        // The author's versions first: everything else is judged by them.
        if let Some(versions) = network.store.versions_topic() {
            network.subscribe(&versions).await?;
        }
        for topic in network.store.topics()? {
            network.subscribe(&topic).await?;
        }
        Ok(network)
    }

    /// This device's author, as it appears on every operation it signs.
    pub fn author(&self) -> String {
        self.credentials.verifying_key().to_hex()
    }

    pub fn store(&self) -> &ToolStore {
        &self.store
    }

    /// Subscribes to the topic of this type and key, the same one on every device.
    pub async fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, ToolNodeError> {
        let topic = self.store.topic(topic_type, key)?;
        self.subscribe(&topic).await?;
        Ok(topic)
    }

    /// Subscribes to the topic. A private one stays pending until someone in it
    /// adds this device.
    pub(crate) async fn subscribe(&self, topic: &Topic) -> Result<(), ToolNodeError> {
        let mut subscriptions = self.subscriptions.lock().await;
        if subscriptions.contains_key(&topic.id) {
            return Ok(());
        }
        let p2panda_topic = p2panda_topic(&topic.id);
        if !self.store.is_private(&topic.topic_type) {
            let (publisher, subscription) = self
                .p2panda
                .stream_from::<Envelope>(p2panda_topic, StreamFrom::Frontier, None)
                .await
                .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
            subscriptions.insert(topic.id, Subscription::Topic(publisher.clone()));
            drop(subscriptions);
            self.listen_ephemeral(topic, None).await?;
            self.take_in(&topic.id, subscription, None).await;
            return self.take_in_from_mailboxes(p2panda_topic, publisher).await;
        }
        let (pending, subscription) = self
            .p2panda
            .space_from::<Envelope>(*p2panda_topic.as_bytes(), StreamFrom::Frontier, None)
            .await
            .map_err(space_error)?;
        let importer = pending.publisher().clone();
        let space = Arc::new(PrivateSpace::default());
        subscriptions.insert(topic.id, Subscription::Space(space.clone()));
        drop(subscriptions);
        self.listen_ephemeral(topic, Some(space.clone())).await?;
        let joining = space.clone();
        self.tasks.lock().await.push(tokio::spawn(async move {
            match pending.joined().await {
                Ok(joined) => {
                    *joining.joined.lock().await = Some(joined);
                    joining.refresh_members().await;
                }
                Err(error) => eprintln!("Could not join a private topic: {error}"),
            }
        }));
        self.take_in(&topic.id, subscription, Some(space)).await;
        self.take_in_from_mailboxes(p2panda_topic, importer).await
    }

    pub(crate) async fn take_in(
        &self,
        topic_id: &TopicId,
        events: impl Stream<Item = StreamEvent<Envelope>> + Unpin + Send + 'static,
        space: Option<Arc<PrivateSpace>>,
    ) {
        self.tasks.lock().await.push(tokio::spawn(take_in(
            self.store.clone(),
            *topic_id,
            events,
            space,
        )));
    }

    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been taken in here.
    pub async fn publish(
        &self,
        topic_id: &TopicId,
        op_type: &str,
        payload: Value,
    ) -> Result<String, ToolNodeError> {
        // Right after a tool is installed, the author's versions may still
        // be on their way.
        self.until_writable(WRITABLE_PATIENCE).await;
        let prepared = self
            .store
            .prepare(topic_id, &self.author(), op_type, &payload)?;
        let envelope = Envelope {
            deps: prepared.deps,
            op_type: op_type.to_string(),
            payload,
            rules: prepared.rules,
        };
        self.publish_envelope(topic_id, envelope).await
    }

    /// Publishes a version of the tool, as its author: the bundle with this
    /// hash, whose rules files have this hash. Resolves with the hash of the
    /// operation that says so.
    pub async fn publish_version(
        &self,
        bundle: &str,
        rules: &str,
    ) -> Result<String, ToolNodeError> {
        self.publish_version_accepting(bundle, rules, None).await
    }

    /// The same, saying which change request the version takes in.
    pub async fn publish_version_accepting(
        &self,
        bundle: &str,
        rules: &str,
        accepts: Option<&str>,
    ) -> Result<String, ToolNodeError> {
        let version = Version {
            hash: String::new(),
            bundle: bundle.to_string(),
            rules: rules.to_string(),
            accepts: accepts.map(str::to_string),
        };
        let deps = self.store.prepare_version(&self.author(), &version)?;
        self.publish_in_versions(VERSION_OP_TYPE, &version, deps)
            .await
    }

    /// Asks the tool's author for a change: the whole edited bundle with
    /// this hash, whose rules files have this hash, made on the version
    /// `based_on`. `summary` says what changed. Resolves with the request's
    /// hash.
    pub async fn publish_change_request(
        &self,
        bundle: &str,
        rules: &str,
        based_on: &str,
        summary: &str,
    ) -> Result<String, ToolNodeError> {
        let request = ChangeRequest {
            hash: String::new(),
            author: String::new(),
            timestamp: 0,
            bundle: bundle.to_string(),
            rules: rules.to_string(),
            based_on: based_on.to_string(),
            summary: summary.to_string(),
        };
        let deps = self
            .store
            .prepare_change_request(&self.author(), &request)?;
        self.publish_in_versions(CHANGE_REQUEST_OP_TYPE, &request, deps)
            .await
    }

    async fn publish_in_versions(
        &self,
        op_type: &str,
        payload: &impl serde::Serialize,
        deps: Vec<String>,
    ) -> Result<String, ToolNodeError> {
        let topic = self
            .store
            .versions_topic()
            .ok_or(NodeError::Rejected(VersionRejection::NoAuthor.into()))?;
        let envelope = Envelope {
            deps,
            op_type: op_type.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|error| ToolNodeError::Publish(error.to_string()))?,
            rules: String::new(),
        };
        self.publish_envelope(&topic.id, envelope).await
    }

    async fn publish_envelope(
        &self,
        topic_id: &TopicId,
        envelope: Envelope,
    ) -> Result<String, ToolNodeError> {
        let topic = p2panda_topic(topic_id);
        let publish_error = |error: String| ToolNodeError::Publish(error);
        let subscriptions = self.subscriptions.lock().await;
        let (hash, log_id) = match subscriptions.get(topic_id) {
            None => return Err(NodeError::UnknownTopic(topic_id.to_string()).into()),
            Some(Subscription::Topic(publisher)) => {
                let published = publisher
                    .publish(envelope)
                    .await
                    .map_err(|error| publish_error(error.to_string()))?;
                (published.hash().to_hex(), LogId::from_topic(topic))
            }
            Some(Subscription::Space(space)) => {
                let joined = space.joined.lock().await;
                let joined = joined
                    .as_ref()
                    .ok_or_else(|| space_error("this device is not in that topic yet"))?;
                let published = joined
                    .publish(envelope)
                    .await
                    .map_err(|error| publish_error(error.to_string()))?;
                (
                    published.hash().to_hex(),
                    application_log_id((*topic.as_bytes()).into()),
                )
            }
        };
        drop(subscriptions);
        self.store.wait_until_final(&hash).await;

        let log = AuthorLog {
            author: self.credentials.verifying_key(),
            log_id,
        };
        self.mailboxes.publish_fast_push(topic, log).await;
        Ok(hash)
    }

    /// Ends its subscriptions, leaves the mailboxes and closes the connection. The
    /// node itself goes away with the last reference to it.
    pub async fn close(&self) {
        for task in self.tasks.lock().await.drain(..) {
            task.abort();
        }
        self.ephemeral.close().await;
        self.mailboxes.close().await;
        for subscription in self
            .subscriptions
            .lock()
            .await
            .drain()
            .map(|(_, subscription)| subscription)
        {
            match subscription {
                Subscription::Topic(publisher) => {
                    let _ = publisher.close().await;
                }
                Subscription::Space(space) => {
                    if let Some(joined) = space.joined.lock().await.take() {
                        let _ = joined.close().await;
                    }
                }
            }
        }
        close_connection(&self.p2panda).await;
        self.pool.close().await;
    }
}

/// Hands every operation p2panda delivers for the topic to the tool's rules,
/// then tells p2panda it has been dealt with. For a private topic, also
/// shows who is in it as that changes.
async fn take_in(
    store: ToolStore,
    topic_id: TopicId,
    mut events: impl Stream<Item = StreamEvent<Envelope>> + Unpin,
    space: Option<Arc<PrivateSpace>>,
) {
    while let Some(event) = events.next().await {
        let operation = match event {
            StreamEvent::Processed { operation, .. } => operation,
            StreamEvent::Space { members, .. } => {
                // Who is in a space reaches whoever is subscribed to its topic; it is
                // shown only to those in it.
                if let Some(space) = &space
                    && space.joined.lock().await.is_some()
                {
                    space.show_members(members);
                }
                continue;
            }
            _ => continue,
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
            rules: envelope.rules,
        };
        if let Err(error) = store.receive(&topic_id, u64::from(header.seq_num), &op) {
            eprintln!("Could not take in {} of {topic_id}: {error}", op.hash);
            continue;
        }
        if let Err(error) = operation.ack().await {
            eprintln!("Could not acknowledge {}: {error}", op.hash);
        }
    }
}

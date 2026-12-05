mod database;
mod error;
mod mailbox;
mod notification;
mod op;
pub mod processors;
mod space;
mod tool_store;
mod topic;

pub use database::{Database, DatabaseError, StoredOp};
pub use error::{NodeError, Rejection};
pub use notification::{BlobIcon, Conversation, LargeIcon, LetterTile, Notification};
pub use op::{Op, Status};
pub use p2panda::Credentials;
pub use space::SpaceMember;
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

use futures::Stream;
use mailbox_client::{
    MailboxClient, MailboxesConfig, NoopUnfetchedBlobTracker, backends::toy::ToyMailboxClient,
    store::MailboxStore,
};
use mailboxes_manager::Mailboxes;
use p2panda::{
    network::MdnsDiscoveryMode,
    node::AckPolicy,
    operation::{LogId, Operation},
    spaces::{Member, application_log_id},
    streams::{StreamEvent, StreamFrom, StreamPublisher},
};
use p2panda_store::SqliteStore;
use serde_json::Value;
use space::PrivateSpace;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::{
    sync::{Mutex, watch},
    task::JoinHandle,
};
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
    #[error("{0}")]
    Space(String),
    #[error(transparent)]
    Node(#[from] NodeError),
}

/// How this device follows a topic: in the open, or as one of the members of
/// a private space.
enum Following {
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
    data: ToolStore,
    credentials: Credentials,
    following: Mutex<HashMap<String, Following>>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
    published: ToolMailboxStore,
    wants_mailbox: AtomicBool,
    pool: sqlx::SqlitePool,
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
            data,
            credentials,
            following: Mutex::new(HashMap::new()),
            tasks: Mutex::new(Vec::new()),
            published,
            wants_mailbox: AtomicBool::new(false),
            pool,
        };
        for topic in network.data.followed_topics()? {
            network.follow(&topic).await?;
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
        self.follow(&topic).await?;
        Ok(topic)
    }

    fn is_private(&self, topic_type: &str) -> bool {
        self.data
            .tool()
            .topic_types
            .get(topic_type)
            .is_some_and(|topic_type| topic_type.private)
    }

    /// Follows the topic. A private one stays pending until someone in it
    /// adds this device.
    async fn follow(&self, topic: &Topic) -> Result<(), ToolNodeError> {
        let mut following = self.following.lock().await;
        if following.contains_key(&topic.topic_ref) {
            return Ok(());
        }
        let p2panda_topic = p2panda_topic(&topic.topic_ref)?;
        if !self.is_private(&topic.topic_type) {
            let (publisher, subscription) = self
                .p2panda
                .stream_from::<Envelope>(p2panda_topic, StreamFrom::Frontier, None)
                .await
                .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
            following.insert(topic.topic_ref.clone(), Following::Topic(publisher.clone()));
            drop(following);
            self.take_in(&topic.topic_ref, subscription, None).await;
            return self.take_in_from_mailboxes(p2panda_topic, publisher).await;
        }
        let (pending, subscription) = self
            .p2panda
            .space_from::<Envelope>(*p2panda_topic.as_bytes(), StreamFrom::Frontier, None)
            .await
            .map_err(space_error)?;
        let importer = pending.publisher().clone();
        let space = Arc::new(PrivateSpace::default());
        following.insert(topic.topic_ref.clone(), Following::Space(space.clone()));
        drop(following);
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
        self.take_in(&topic.topic_ref, subscription, Some(space))
            .await;
        self.take_in_from_mailboxes(p2panda_topic, importer).await
    }

    /// Starts a private topic of this type, with this device as its first
    /// member, able to add others. The key should be new: someone else may
    /// have started a topic with the same type and key.
    pub async fn create_space(&self, topic_type: &str, key: &str) -> Result<Topic, ToolNodeError> {
        if !self.is_private(topic_type) {
            return Err(space_error(format!(
                "topic type {topic_type} is not private"
            )));
        }
        let topic = self.data.topic(topic_type, key)?;
        let mut following = self.following.lock().await;
        if following.contains_key(&topic.topic_ref) {
            return Err(space_error(format!(
                "this device already follows the {topic_type} topic {key}"
            )));
        }
        let p2panda_topic = p2panda_topic(&topic.topic_ref)?;
        let (created, subscription) = self
            .p2panda
            .create_space_with_id::<Envelope>(*p2panda_topic.as_bytes())
            .await
            .map_err(space_error)?;
        let importer = created.publisher().clone();
        let space = Arc::new(PrivateSpace::joined(created));
        space.refresh_members().await;
        following.insert(topic.topic_ref.clone(), Following::Space(space.clone()));
        drop(following);
        self.take_in(&topic.topic_ref, subscription, Some(space))
            .await;
        self.take_in_from_mailboxes(p2panda_topic, importer).await?;
        Ok(topic)
    }

    async fn take_in(
        &self,
        topic_ref: &str,
        events: impl Stream<Item = StreamEvent<Envelope>> + Unpin + Send + 'static,
        space: Option<Arc<PrivateSpace>>,
    ) {
        self.tasks.lock().await.push(tokio::spawn(take_in(
            self.data.clone(),
            topic_ref.to_string(),
            events,
            space,
        )));
    }

    async fn take_in_from_mailboxes(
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

    async fn private_space(&self, topic_ref: &str) -> Result<Arc<PrivateSpace>, ToolNodeError> {
        match self.following.lock().await.get(topic_ref) {
            Some(Following::Space(space)) => Ok(space.clone()),
            Some(Following::Topic(_)) => Err(space_error(format!("{topic_ref} is not private"))),
            None => Err(NodeError::UnknownTopic(topic_ref.to_string()).into()),
        }
    }

    /// What someone else needs to add this device to a private topic.
    pub async fn key_bundle(&self) -> Result<String, ToolNodeError> {
        // The bundle is made when the node starts, and may not be ready yet.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            match self.p2panda.me().await {
                Ok(me) => return Ok(space::to_hex(&me.to_bytes())),
                Err(error) if tokio::time::Instant::now() > deadline => {
                    return Err(space_error(error));
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    }

    /// Adds whoever this key bundle belongs to; `access` is "read", "write"
    /// or "manage".
    pub async fn add_member(
        &self,
        topic_ref: &str,
        key_bundle: &str,
        access: &str,
    ) -> Result<String, ToolNodeError> {
        let access = space::access_level(access)
            .ok_or_else(|| space_error(format!("{access} is not read, write or manage")))?;
        let bytes =
            space::from_hex(key_bundle).ok_or_else(|| space_error("that is not a key bundle"))?;
        let member = Member::from_bytes(&bytes).map_err(space_error)?;
        let member_id = member.id();
        self.p2panda
            .register_member(member)
            .await
            .map_err(space_error)?;
        let space = self.private_space(topic_ref).await?;
        {
            let joined = space.joined.lock().await;
            let joined = joined
                .as_ref()
                .ok_or_else(|| space_error("this device is not in that topic yet"))?;
            joined.add(member_id, access).await.map_err(space_error)?;
        }
        space.refresh_members().await;
        self.mailboxes
            .request_sync(Some(p2panda_topic(topic_ref)?))
            .await;
        Ok(member_id.to_hex())
    }

    /// Removes the member: what is written from now on is out of their reach.
    pub async fn remove_member(&self, topic_ref: &str, member: &str) -> Result<(), ToolNodeError> {
        let member = p2panda_core::identity::VerifyingKey::from_str(member).map_err(space_error)?;
        let space = self.private_space(topic_ref).await?;
        {
            let joined = space.joined.lock().await;
            let joined = joined
                .as_ref()
                .ok_or_else(|| space_error("this device is not in that topic yet"))?;
            joined.remove(member).await.map_err(space_error)?;
        }
        space.refresh_members().await;
        self.mailboxes
            .request_sync(Some(p2panda_topic(topic_ref)?))
            .await;
        Ok(())
    }

    /// Who is in the private topic, as it changes. Empty until this device is in it.
    pub async fn members(
        &self,
        topic_ref: &str,
    ) -> Result<watch::Receiver<Vec<SpaceMember>>, ToolNodeError> {
        Ok(self.private_space(topic_ref).await?.members.subscribe())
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
        let topic = p2panda_topic(topic_ref)?;
        let publish_error = |error: String| ToolNodeError::Publish(error);
        let following = self.following.lock().await;
        let (hash, log_id) = match following.get(topic_ref) {
            None => return Err(NodeError::UnknownTopic(topic_ref.to_string()).into()),
            Some(Following::Topic(publisher)) => {
                let published = publisher
                    .publish(envelope)
                    .await
                    .map_err(|error| publish_error(error.to_string()))?;
                (published.hash().to_hex(), LogId::from_topic(topic))
            }
            Some(Following::Space(space)) => {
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
        drop(following);
        self.data.wait_until_final(&hash).await;

        let log = AuthorLog {
            author: self.credentials.verifying_key(),
            log_id,
        };
        self.mailboxes.publish_fast_push(topic, log).await;
        Ok(hash)
    }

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

    /// Stops following, leaves the mailboxes and closes the connection. The
    /// node itself goes away with the last reference to it.
    pub async fn close(&self) {
        for task in self.tasks.lock().await.drain(..) {
            task.abort();
        }
        self.mailboxes.close().await;
        for following in self
            .following
            .lock()
            .await
            .drain()
            .map(|(_, following)| following)
        {
            match following {
                Following::Topic(publisher) => {
                    let _ = publisher.close().await;
                }
                Following::Space(space) => {
                    if let Some(joined) = space.joined.lock().await.take() {
                        let _ = joined.close().await;
                    }
                }
            }
        }
        // Dropping the node leaves its connection open, so close it here.
        if let Ok(endpoint) = self.p2panda.endpoint()
            && let Ok(iroh_endpoint) = endpoint.endpoint().await
        {
            let _ = tokio::time::timeout(Duration::from_secs(3), iroh_endpoint.close()).await;
        }
        // Its worker threads would otherwise outlive the node, still holding
        // the encrypted database when the process exits.
        self.pool.close().await;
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
/// then tells p2panda it has been dealt with. For a private topic, also
/// shows who is in it as that changes.
async fn take_in(
    data: ToolStore,
    topic_ref: String,
    mut events: impl Stream<Item = StreamEvent<Envelope>> + Unpin,
    space: Option<Arc<PrivateSpace>>,
) {
    while let Some(event) = events.next().await {
        let operation = match event {
            StreamEvent::Processed { operation, .. } => operation,
            StreamEvent::Space { members, .. } => {
                // Who is in a space reaches whoever follows its topic; it is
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

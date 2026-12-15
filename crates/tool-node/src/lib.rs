mod api;
mod blob_crypto;
mod blob_sync;
mod blobs;
mod database;
mod ephemeral;
mod error;
mod peers;
pub mod processors;
mod relay;
mod space;
mod status;
#[cfg(feature = "testing")]
pub mod testing;
mod tool_store;
mod topic;
mod updates;
mod versions;

pub use async_trait::async_trait;
pub use blob_sync::ShownBlob;
pub use blob_sync::fetch_bundle_from_relay;
pub use blobs::{Blobs, MAX_BLOB_BYTES, NamesBlob};
pub use database::{Database, DatabaseError, StoredOp};
pub use ephemeral::{EphemeralMessage, MAX_EPHEMERAL_BYTES};
pub use error::{NodeError, Rejection};
pub use p2panda::{Credentials, RelayUrl};
pub use p2panda_core::SeqNum;
pub use relay::{
    AuthorLog, BlobRelay, Heights, OperationRelay, RelayedOperation, Relays, Synced, encoded_length,
};
pub use status::Status;
pub use tool::Op;
pub use tool::TopicId;
pub use tool::api::{Log, LoggedOp, Member, NewOperations, TopicLog};
pub use tool::{BlobIcon, Conversation, LargeIcon, LetterTile, Notification};
pub use tool_store::ToolStore;
pub use topic::Topic;
pub use updates::{Update, published_by_its_author};
pub use versions::{
    CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, Decline, RequestState, VERSION_OP_TYPE,
    Version, VersionRejection,
};

use std::{collections::HashMap, path::Path, sync::Arc, time::Duration};

use futures::Stream;
use p2panda::{
    network::MdnsDiscoveryMode,
    node::AckPolicy,
    spaces::{Space, SpaceSubscription},
    streams::{StreamEvent, StreamFrom, StreamPublisher},
};
use p2panda_store::SqliteStore;
use serde_json::Value;
use space::PrivateSpace;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::{sync::Mutex, task::JoinHandle};
use tokio_stream::StreamExt;

use processors::Envelope;
use tool::{BlobHash, BundleHash, RulesHash, Tool};

const DATA_DATABASE: &str = "data.db";
const NETWORK_DATABASE: &str = "network.db";

#[derive(thiserror::Error, Debug)]
pub enum ToolNodeError {
    #[error("the tool's node could not start: {0}")]
    Spawn(String),
    #[error("the tool's database could not be opened: {0}")]
    Database(String),
    #[error("the operation could not be published: {0}")]
    Publish(String),
    #[error("the relay could not be reached: {0}")]
    Relay(String),
    #[error("{0}")]
    Space(String),
    #[error("the tool's blobs could not be kept or fetched: {0}")]
    Blobs(String),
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

/// Everything one tool has on this device, running while the tool is open:
/// its data and rules and its p2panda node, all in the tool's folder, kept in
/// step with the relay. Everything it receives, from peers or the relay, goes
/// through the tool's rules before anyone sees it.
pub struct ToolNode {
    p2panda: Arc<p2panda::Node>,
    relays: Option<Relays>,
    peers: Option<Arc<peers::Peers>>,
    relayed: Mutex<HashMap<p2panda::Topic, relay::RelayedTopic>>,
    store: ToolStore,
    credentials: Credentials,
    subscriptions: Mutex<HashMap<TopicId, Subscription>>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
    /// p2panda's own store of the tool's logs, as signed.
    logs: SqliteStore,
    pool: sqlx::SqlitePool,
    ephemeral: ephemeral::Ephemeral,
    members_changed: tokio::sync::broadcast::Sender<TopicId>,
    blob_sync: blob_sync::BlobSync,
}

/// Past these, whoever listens too slowly misses some: it then reads the
/// members again the next time it is told.
const MEMBER_CHANGES_KEPT: usize = 64;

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
    /// Opens the tool's node and looks for others in its network: on the
    /// local network, and through `iroh_relay`, if given, over the internet.
    /// Keeps it in step with `relays`, if given. `dir` holds this tool's databases;
    /// the blobs its operations name are kept in, and served from, `blobs`,
    /// which every tool on the device shares.
    pub async fn open(
        tool: Arc<Tool>,
        credentials: Credentials,
        blobs: Blobs,
        relays: Option<Relays>,
        iroh_relay: Option<RelayUrl>,
        dir: &Path,
    ) -> Result<Self, ToolNodeError> {
        let store = open_store(tool, dir)?;
        // Shared with p2panda so the relay sync can read its logs.
        let pool = open_pool(&dir.join(NETWORK_DATABASE)).await?;
        let mut builder = p2panda::Node::builder();
        if let Some(url) = &iroh_relay {
            builder = builder.relay_url(url.clone());
        }
        let p2panda = builder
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
        let p2panda = Arc::new(p2panda);
        let peers = iroh_relay.map(|url| {
            Arc::new(peers::Peers::new(
                p2panda.clone(),
                url,
                credentials.verifying_key(),
            ))
        });
        let endpoint = p2panda
            .endpoint()
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let (blob_sync, serving) = blob_sync::BlobSync::start(
            blobs,
            store.clone(),
            endpoint,
            relays.as_ref().map(|relays| relays.blobs.clone()),
            credentials.verifying_key().to_hex(),
        )
        .await
        .map_err(ToolNodeError::Spawn)?;
        let fetching = tokio::spawn(blob_sync.clone().fetch_wanted());

        let network = ToolNode {
            p2panda,
            relays,
            peers,
            relayed: Mutex::new(HashMap::new()),
            store,
            credentials,
            subscriptions: Mutex::new(HashMap::new()),
            tasks: Mutex::new(vec![serving, fetching]),
            logs: SqliteStore::from_pool(pool.clone()),
            pool,
            ephemeral: ephemeral::Ephemeral::default(),
            members_changed: tokio::sync::broadcast::channel(MEMBER_CHANGES_KEPT).0,
            blob_sync,
        };
        // The author is the one everyone who has the tool hears from.
        if let Some(peers) = &network.peers
            && let Some(author) = network
                .store
                .tool()
                .genesis()
                .and_then(|g| g.author.parse().ok())
        {
            peers.meet(author).await;
        }
        // The author's versions first: everything else is judged by them.
        network.subscribe(&network.store.versions_topic()).await?;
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
        if self.store.is_private(&topic.topic_type)? {
            return self.subscribe_private(subscriptions, topic, None).await;
        }
        let p2panda_topic = p2panda_topic(&topic.id);
        let (publisher, subscription) = self
            .p2panda
            .stream_from::<Envelope>(p2panda_topic, StreamFrom::Frontier, None)
            .await
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        subscriptions.insert(topic.id, Subscription::Topic(publisher.clone()));
        drop(subscriptions);
        self.listen_ephemeral(topic, None).await?;
        self.take_in(&topic.id, subscription, None).await;
        self.relay_topic(p2panda_topic, publisher).await;
        Ok(())
    }

    /// Subscribes to a private topic: one this device has just `created`,
    /// with its events, or else one it waits to be let into. `subscriptions`
    /// stays locked until it is among them, so nobody subscribes twice.
    async fn subscribe_private(
        &self,
        mut subscriptions: tokio::sync::MutexGuard<'_, HashMap<TopicId, Subscription>>,
        topic: &Topic,
        created: Option<(Space<Envelope>, SpaceSubscription<Envelope>)>,
    ) -> Result<(), ToolNodeError> {
        let p2panda_topic = p2panda_topic(&topic.id);
        let space = Arc::new(PrivateSpace::new(topic.id, self.members_changed.clone()));
        let (importer, events) = match created {
            Some((created, events)) => {
                let importer = created.publisher().clone();
                *space.joined.lock().await = Some(created);
                space.refresh_members().await;
                (importer, events)
            }
            None => {
                let (pending, events) = self
                    .p2panda
                    .space_from::<Envelope>(*p2panda_topic.as_bytes(), StreamFrom::Frontier, None)
                    .await
                    .map_err(space_error)?;
                let importer = pending.publisher().clone();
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
                (importer, events)
            }
        };
        subscriptions.insert(topic.id, Subscription::Space(space.clone()));
        drop(subscriptions);
        self.listen_ephemeral(topic, Some(space.clone())).await?;
        self.take_in(&topic.id, events, Some(space)).await;
        self.relay_topic(p2panda_topic, importer).await;
        Ok(())
    }

    pub(crate) async fn take_in(
        &self,
        topic_id: &TopicId,
        events: impl Stream<Item = StreamEvent<Envelope>> + Unpin + Send + 'static,
        space: Option<Arc<PrivateSpace>>,
    ) {
        self.tasks.lock().await.push(tokio::spawn(take_in(
            self.store.clone(),
            self.blob_sync.clone(),
            *topic_id,
            events,
            space,
        )));
    }

    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been taken in here.
    /// Refused until the author's version with the rules of the bundle this
    /// device runs has arrived. Every blob it names must be on this device;
    /// in a private topic, it names them encrypted to the topic's space.
    pub async fn publish(
        &self,
        topic_id: &TopicId,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<String, ToolNodeError> {
        for blob in &blobs {
            if !self.blob_sync.blobs.has(*blob).await {
                return Err(ToolNodeError::Blobs(format!(
                    "the blob {blob} is not on this device"
                )));
            }
        }
        let blobs = match self.private_space(topic_id).await {
            Ok(space) => self.encrypted(&space, blobs).await?,
            Err(_) => blobs,
        };
        let deps = self
            .store
            .prepare(topic_id, &self.author(), op_type, &payload, &blobs)?;
        let envelope = Envelope {
            deps,
            op_type: op_type.to_string(),
            payload,
            blobs,
            rules: self.store.tool().rules_hash().to_string(),
        };
        self.publish_envelope(topic_id, envelope).await
    }

    /// Publishes a version of the tool, as its author: this bundle, whose
    /// rules files have this hash, taking in the change request `accepts`
    /// if it does. The bundle must be on this device: the version names it,
    /// and it travels with it. Resolves with the hash of the operation that
    /// says so.
    pub async fn publish_version(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        accepts: Option<&str>,
    ) -> Result<String, ToolNodeError> {
        let version = Version {
            hash: String::new(),
            bundle,
            rules,
            accepts: accepts.map(str::to_string),
        };
        self.has_bundle(bundle).await?;
        let deps = self.store.prepare_version(&self.author(), &version)?;
        self.publish_in_versions(VERSION_OP_TYPE, &version, deps, Some(bundle))
            .await
    }

    /// Asks the tool's author for a change: the whole edited bundle, whose
    /// rules files have this hash, made on the version `based_on`. The bundle must be on this device, and travels
    /// with the request. Resolves with the request's hash.
    pub async fn publish_change_request(
        &self,
        bundle: BundleHash,
        rules: RulesHash,
        based_on: &str,
    ) -> Result<String, ToolNodeError> {
        let request = ChangeRequest {
            hash: String::new(),
            author: String::new(),
            timestamp: 0,
            bundle,
            rules,
            based_on: based_on.to_string(),
            state: RequestState::Waiting,
        };
        self.has_bundle(bundle).await?;
        let deps = self
            .store
            .prepare_change_request(&self.author(), &request)?;
        self.publish_in_versions(CHANGE_REQUEST_OP_TYPE, &request, deps, Some(bundle))
            .await
    }

    /// Turns down a change request, as the tool's author. Resolves with the
    /// decline's hash.
    pub async fn decline_change_request(&self, request: &str) -> Result<String, ToolNodeError> {
        let decline = Decline {
            declines: request.to_string(),
        };
        let deps = self.store.prepare_decline(&self.author(), &decline)?;
        self.publish_in_versions(DECLINE_OP_TYPE, &decline, deps, None)
            .await
    }

    async fn publish_in_versions(
        &self,
        op_type: &str,
        payload: &impl serde::Serialize,
        deps: Vec<String>,
        bundle: Option<BundleHash>,
    ) -> Result<String, ToolNodeError> {
        let envelope = Envelope {
            deps,
            op_type: op_type.to_string(),
            payload: serde_json::to_value(payload)
                .map_err(|error| ToolNodeError::Publish(error.to_string()))?,
            blobs: bundle
                .map(|bundle| BlobHash::from(*bundle.as_bytes()))
                .into_iter()
                .collect(),
            rules: String::new(),
        };
        let topic = self.store.tool().versions_topic_id();
        self.publish_envelope(&topic, envelope).await
    }

    async fn publish_envelope(
        &self,
        topic_id: &TopicId,
        envelope: Envelope,
    ) -> Result<String, ToolNodeError> {
        let topic = p2panda_topic(topic_id);
        let publish_error = |error: String| ToolNodeError::Publish(error);
        let named = envelope.blobs.clone();
        let subscriptions = self.subscriptions.lock().await;
        let hash = match subscriptions.get(topic_id) {
            None => return Err(NodeError::UnknownTopic(topic_id.to_string()).into()),
            Some(Subscription::Topic(publisher)) => publisher
                .publish(envelope)
                .await
                .map_err(|error| publish_error(error.to_string()))?
                .hash()
                .to_hex(),
            Some(Subscription::Space(space)) => space
                .joined()
                .await?
                .publish(envelope)
                .await
                .map_err(|error| publish_error(error.to_string()))?
                .hash()
                .to_hex(),
        };
        drop(subscriptions);
        self.store.wait_until_final(&hash).await;
        if let Ok(Some(topic_type)) = self.store.topic_type(topic_id) {
            self.blob_sync.keep_named(&hash, &topic_type, &named).await;
        }
        self.nudge_relay(Some(&topic)).await;
        Ok(hash)
    }

    /// Ends its subscriptions and closes the connection. The node itself goes
    /// away with the last reference to it.
    pub async fn close(&self) {
        for task in self.tasks.lock().await.drain(..) {
            task.abort();
        }
        self.ephemeral.close().await;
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
    blob_sync: blob_sync::BlobSync,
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
            blobs: envelope.blobs,
            rules: envelope.rules,
        };
        if let Err(error) = store.receive(&topic_id, u64::from(header.seq_num), &op) {
            eprintln!("Could not take in {} of {topic_id}: {error}", op.hash);
            continue;
        }
        blob_sync.received(topic_id, &op);
        if let Err(error) = operation.ack().await {
            eprintln!("Could not acknowledge {}: {error}", op.hash);
        }
    }
}

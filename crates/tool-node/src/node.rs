use std::{path::Path, sync::Arc, time::Duration};

use iroh::EndpointAddr;
use p2panda::{Credentials, RelayUrl, network::MdnsDiscoveryMode, node::AckPolicy};
use p2panda_store::SqliteStore;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::sync::broadcast;
use tool::{Tool, TopicId};

use crate::{
    Blobs, Database, Envelope, EphemeralMessage, NewOperations, Relays, SpaceTopic, StoreError,
    ToolBlobs, ToolStore, ToolTopic, Topic, VersionsTopic,
    ephemeral::Ephemeral,
    open_topic::OpenTopics,
    peers::Peers,
    relay::{NodeRelay, SyncedTopics},
    spaces::{OpenSpaces, ToolSpaces, space_error, to_hex},
    topics::ToolTopics,
};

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
    Node(#[from] StoreError),
}

/// Everything one tool has on this device, running while the tool is open:
/// its data and rules and its p2panda node, all in the tool's folder, kept in
/// step with the relay. Everything it receives, from peers or the relay, goes
/// through the tool's rules before anyone sees it.
pub struct ToolNode {
    p2panda: Arc<p2panda::Node>,
    credentials: Credentials,
    pub(crate) store: ToolStore,
    versions: VersionsTopic,
    topics: Arc<ToolTopics>,
    pub(crate) spaces: Arc<ToolSpaces>,
    blobs: ToolBlobs,
    relay: NodeRelay,
    ephemeral: Ephemeral,
    pool: sqlx::SqlitePool,
}

/// Past these, whoever listens too slowly misses some: it then reads the
/// members again the next time it is told.
const MEMBER_CHANGES_KEPT: usize = 64;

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

/// Looks for others in the tool's network on the local network, and through
/// `iroh_relay`, if given, over the internet.
async fn spawn_p2panda(
    tool: &Tool,
    credentials: &Credentials,
    pool: &sqlx::SqlitePool,
    iroh_relay: Option<&RelayUrl>,
) -> Result<Arc<p2panda::Node>, ToolNodeError> {
    let mut builder = p2panda::Node::builder();
    if let Some(url) = iroh_relay {
        builder = builder.relay_url(url.clone());
    }
    let p2panda = builder
        .network_id(*tool.network_id().as_bytes())
        .credentials(credentials.clone())
        .database_pool(pool.clone())
        .mdns_mode(MdnsDiscoveryMode::Active)
        // An operation counts as handled once it went through the tool's
        // rules, not as soon as p2panda hands it over.
        .ack_policy(AckPolicy::Explicit)
        .spawn()
        .await
        .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
    Ok(Arc::new(p2panda))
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
        let p2panda = spawn_p2panda(store.tool(), &credentials, &pool, iroh_relay.as_ref()).await?;
        let logs = SqliteStore::from_pool(pool.clone());
        let me = credentials.verifying_key();
        let peers = iroh_relay.map(|url| Arc::new(Peers::new(p2panda.clone(), url, me)));
        let me = me.to_hex();

        let open_spaces = Arc::<OpenSpaces<Envelope>>::default();
        let blob_relay = relays.as_ref().map(|relays| relays.blobs.clone());
        let blobs = ToolBlobs::start(
            blobs,
            &store,
            &p2panda,
            blob_relay,
            &me,
            open_spaces.clone(),
        )
        .await?;
        let relay = NodeRelay::new(relays.as_ref(), &logs);
        let ephemeral = Ephemeral::new(store.clone(), me.clone());
        // The author's versions first: everything else is validated by them.
        let versions = VersionsTopic::open(
            &p2panda,
            &store,
            blobs.device(),
            &relay,
            &peers,
            &ephemeral,
            &me,
        )
        .await?;
        let topics = Arc::new(ToolTopics {
            open_topics: OpenTopics::default(),
            p2panda: p2panda.clone(),
            store: store.clone(),
            blobs: blobs.device().clone(),
            relay: relay.clone(),
            peers: peers.clone(),
            ephemeral: ephemeral.clone(),
            me: me.clone(),
        });
        let spaces = Arc::new(ToolSpaces {
            open_spaces,
            p2panda: p2panda.clone(),
            logs,
            store: store.clone(),
            blobs: blobs.device().clone(),
            relay: relay.clone(),
            peers: peers.clone(),
            ephemeral: ephemeral.clone(),
            me,
            members_changed: broadcast::channel(MEMBER_CHANGES_KEPT).0,
        });
        relay.start(SyncedTopics {
            versions: versions.importer(),
            topics: topics.clone(),
            spaces: spaces.clone(),
        });
        let node = ToolNode {
            p2panda,
            credentials,
            store,
            versions,
            topics,
            spaces,
            blobs,
            relay,
            ephemeral,
            pool,
        };
        // The author is the one everyone who has the tool hears from.
        if let Some(peers) = &peers
            && let Some(author) = node
                .store
                .tool()
                .genesis()
                .and_then(|g| g.author.parse().ok())
        {
            peers.meet(author).await;
        }
        for topic in node.store.operations.topics()? {
            if node.store.operations.is_private(&topic.topic_type)? {
                node.spaces.wait_to_join(&topic).await?;
            } else {
                node.topics.open(&topic).await?;
            }
        }
        Ok(node)
    }

    /// This device's author, as it appears on every operation it signs.
    pub fn author(&self) -> String {
        self.credentials.verifying_key().to_hex()
    }

    /// What someone else needs to add this device to a private topic.
    pub async fn key_bundle(&self) -> Result<String, ToolNodeError> {
        // The bundle is made when the node starts, and may not be ready yet.
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            match self.p2panda.me().await {
                Ok(me) => return Ok(to_hex(&me.to_bytes())),
                Err(error) if tokio::time::Instant::now() > deadline => {
                    return Err(space_error(error));
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    }

    /// The tool as this device runs it.
    pub fn tool(&self) -> &Tool {
        self.store.tool()
    }

    pub fn versions(&self) -> &VersionsTopic {
        &self.versions
    }

    pub fn blobs(&self) -> &ToolBlobs {
        &self.blobs
    }

    /// The tool's own topics this device is subscribed to, private or not.
    pub fn list_topics(&self) -> Result<Vec<Topic>, StoreError> {
        self.store.operations.topics()
    }

    /// Opens the topic of this type and key, the same one on every device.
    pub async fn topic(&self, topic_type: &str, key: &str) -> Result<ToolTopic, ToolNodeError> {
        let topic = self.store.operations.topic(topic_type, key)?;
        self.topics.open(&topic).await
    }

    /// A topic in the open that this device already syncs.
    pub async fn open_topic(&self, topic_id: &TopicId) -> Result<ToolTopic, ToolNodeError> {
        let open = self.topics.get(topic_id).await;
        open.ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()).into())
    }

    /// Starts a private topic of this type, with this device as its first
    /// member, able to add others. p2panda gives it its ref.
    pub async fn create_space(&self, topic_type: &str) -> Result<SpaceTopic, ToolNodeError> {
        self.spaces.create(topic_type).await
    }

    /// Subscribes to the private topic someone shared, pending until someone in it
    /// adds this device.
    pub async fn join_space(
        &self,
        topic_type: &str,
        topic_id: TopicId,
    ) -> Result<SpaceTopic, ToolNodeError> {
        let topic = self.store.operations.space(topic_type, topic_id)?;
        self.spaces.wait_to_join(&topic).await
    }

    /// A private topic that this device already syncs.
    pub async fn open_space(&self, topic_id: &TopicId) -> Result<SpaceTopic, ToolNodeError> {
        if let Some(open) = self.spaces.get(topic_id).await {
            return Ok(open);
        }
        Err(match self.topics.get(topic_id).await {
            Some(_) => space_error(format!("{topic_id} is not private")),
            None => StoreError::UnknownTopic(topic_id.to_string()).into(),
        })
    }

    /// Each log of the tool's own topics that gets new valid operations from
    /// now on, with its length then. Whoever listens too slowly to hear them
    /// all reads `log_lengths` instead.
    pub fn new_operations(&self) -> broadcast::Receiver<NewOperations> {
        self.store.operations.new_operations()
    }

    /// Every log of the tool's own topics, with its length now.
    pub fn log_lengths(&self) -> Result<Vec<NewOperations>, StoreError> {
        let mut logs = Vec::new();
        for topic in self.list_topics()? {
            for log in self.store.operations.all_logs_for_topic(&topic.id)? {
                logs.push(NewOperations {
                    topic_id: topic.id.to_string(),
                    log_id: log.log_id,
                    author: log.author,
                    length: log.length,
                });
            }
        }
        Ok(logs)
    }

    /// Each private topic whose members change, from now on.
    pub fn members_changed(&self) -> broadcast::Receiver<TopicId> {
        self.spaces.members_changed.subscribe()
    }

    /// Every short-lived message this node accepts from now on, from any topic.
    pub fn ephemeral_messages(&self) -> broadcast::Receiver<EphemeralMessage> {
        self.ephemeral.messages()
    }

    /// Where others in the tool's network dial this node.
    pub fn endpoint_addr(&self) -> EndpointAddr {
        self.blobs.endpoint_addr()
    }

    /// Tells this node where another one of the tool's network is, as
    /// finding it on the local network would.
    #[cfg(feature = "testing")]
    pub async fn meet_at(&self, addr: EndpointAddr) -> Result<(), ToolNodeError> {
        let met = self.p2panda.insert_node_addr(addr).await;
        met.map_err(|error| ToolNodeError::Spawn(error.to_string()))
    }

    /// Closes every topic and the connection. The node itself goes away with
    /// the last reference to it.
    pub async fn close(&self) {
        self.blobs.stop();
        self.relay.stop();
        self.versions.close().await;
        self.topics.close().await;
        self.spaces.close().await;
        close_connection(&self.p2panda).await;
        self.pool.close().await;
    }

    /// Closes once the relay holds every operation this device published
    /// and every blob the tool needs that is here, so whoever the tool is
    /// shared with gets it even if the person left right away; after
    /// `limit`, closes anyway and the rest goes next time.
    pub async fn close_once_delivered(&self, limit: Duration) {
        self.relay.nudge();
        let me = self.credentials.verifying_key();
        let deadline = tokio::time::Instant::now() + limit;
        while tokio::time::Instant::now() < deadline {
            let mut open = vec![self.store.versions_topic_id()];
            open.extend(self.topics.open_topics.ids().await);
            open.extend(self.spaces.open_spaces.ids().await);
            match self.relay.holds_all_of(&open, me).await {
                Ok(true) if self.blobs.has_nothing_left_to_send().await => break,
                Ok(_) => tokio::time::sleep(Duration::from_millis(200)).await,
                Err(error) => {
                    eprintln!("{error}");
                    break;
                }
            }
        }
        self.close().await;
    }
}

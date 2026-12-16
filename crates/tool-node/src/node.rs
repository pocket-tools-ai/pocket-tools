use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use iroh::EndpointAddr;
use p2panda::{Credentials, RelayUrl, network::MdnsDiscoveryMode, node::AckPolicy};
use p2panda_store::SqliteStore;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::{sync::broadcast, task::AbortHandle};
use tool::{Author, Tool, TopicId};
use tool_store::{Database, StoreError, StoreEvent, ToolStore, Topic};

use crate::{
    Blobs, NewOperations, NodeEvent, NodeEvents, Relays, SpaceTopic, ToolBlobs, ToolNodeError,
    ToolTopic, VersionsTopic,
    ephemeral::Ephemeral,
    events::KEPT_OF_THE_NODES_OWN,
    open_topic::OpenTopics,
    p2panda_ids::author,
    peers::dial_authors,
    relay::{NodeRelay, SyncedTopics},
    spaces::{OpenSpaces, ToolSpaces, space_error},
    topics::ToolTopics,
};

const DATA_DATABASE: &str = "data.db";
const NETWORK_DATABASE: &str = "network.db";

pub struct ToolNodeConfig {
    pub tool: Arc<Tool>,
    pub credentials: Credentials,
    /// Every tool on the device shares them.
    pub blobs: Blobs,
    pub relays: Option<Relays>,
    /// Without one, others are found on the local network only.
    pub iroh_relay: Option<RelayUrl>,
    /// Holds this tool's databases.
    pub dir: PathBuf,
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
    only_the_node_knows: broadcast::Sender<NodeEvent>,
    /// Only with an iroh relay to dial them through.
    dialing_authors: Option<AbortHandle>,
    pool: sqlx::SqlitePool,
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
async fn close_connection(node: &p2panda::Node) {
    if let Ok(endpoint) = node.endpoint()
        && let Ok(iroh_endpoint) = endpoint.endpoint().await
    {
        let _ = tokio::time::timeout(Duration::from_secs(3), iroh_endpoint.close()).await;
    }
}

impl ToolNode {
    /// Opens the tool's node and looks for others in its network, and keeps
    /// it in step with the relays, if given.
    pub async fn open(config: ToolNodeConfig) -> Result<Self, ToolNodeError> {
        let ToolNodeConfig {
            tool,
            credentials,
            blobs,
            relays,
            iroh_relay,
            dir,
        } = config;
        let store = open_store(tool, &dir)?;
        // Shared with p2panda so the relay sync can read its logs.
        let pool = open_pool(&dir.join(NETWORK_DATABASE)).await?;
        let p2panda = spawn_p2panda(store.tool(), &credentials, &pool, iroh_relay.as_ref()).await?;
        let logs = SqliteStore::from_pool(pool.clone());
        let me = author(&credentials.verifying_key());

        let blob_relay = relays.as_ref().map(|relays| relays.blobs.clone());
        let blobs = ToolBlobs::start(blobs, &store, &p2panda, blob_relay, me).await?;
        let relay = NodeRelay::new(relays.as_ref(), &logs);
        let only_the_node_knows = broadcast::channel(KEPT_OF_THE_NODES_OWN).0;
        let ephemeral = Ephemeral {
            store: store.clone(),
            me,
            events: only_the_node_knows.clone(),
        };
        // The author's versions first: everything else is validated by them.
        let versions = VersionsTopic::open(&p2panda, &store, blobs.device(), &relay, me).await?;
        let topics = Arc::new(ToolTopics {
            open_topics: OpenTopics::default(),
            p2panda: p2panda.clone(),
            store: store.clone(),
            blobs: blobs.device().clone(),
            relay: relay.clone(),
            ephemeral: ephemeral.clone(),
            me,
        });
        let spaces = Arc::new(ToolSpaces {
            open_spaces: OpenSpaces::default(),
            p2panda: p2panda.clone(),
            logs,
            store: store.clone(),
            blobs: blobs.device().clone(),
            relay: relay.clone(),
            ephemeral,
            me,
            events: only_the_node_knows.clone(),
        });
        relay.start(SyncedTopics {
            versions: versions.importer(),
            topics: topics.clone(),
            spaces: spaces.clone(),
        });
        let dialing_authors =
            iroh_relay.map(|url| dial_authors(p2panda.clone(), url, me, store.clone()));
        let node = ToolNode {
            p2panda,
            credentials,
            store,
            versions,
            topics,
            spaces,
            blobs,
            relay,
            only_the_node_knows,
            dialing_authors,
            pool,
        };
        for topic in node.store.topics.subscribed()? {
            if node.store.topics.is_private(&topic.topic_type)? {
                node.spaces.wait_to_join(&topic).await?;
            } else {
                node.topics.open(&topic).await?;
            }
        }
        Ok(node)
    }

    /// This device's author, as it appears on every operation it signs.
    pub fn author(&self) -> Author {
        author(&self.credentials.verifying_key())
    }

    /// What someone else needs to add this device to a private topic.
    pub async fn key_bundle(&self) -> Result<String, ToolNodeError> {
        // p2panda's node has made the bundle by the time it has started.
        let me = self.p2panda.me().await.map_err(space_error)?;
        Ok(hex::encode(me.to_bytes()))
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
        self.store.topics.subscribed()
    }

    /// Opens the topic of this type and key, the same one on every device.
    pub async fn topic(&self, topic_type: &str, key: &str) -> Result<ToolTopic, ToolNodeError> {
        let topic = self.store.topics.topic(topic_type, key)?;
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
        let topic = self.store.topics.space(topic_type, topic_id)?;
        self.spaces.wait_to_join(&topic).await
    }

    /// A private topic that this device already syncs.
    pub async fn open_space(&self, topic_id: &TopicId) -> Result<SpaceTopic, ToolNodeError> {
        if let Some(open) = self.spaces.get(topic_id).await {
            return Ok(open);
        }
        Err(match self.topics.get(topic_id).await {
            Some(_) => ToolNodeError::NotPrivate(*topic_id),
            None => StoreError::UnknownTopic(topic_id.to_string()).into(),
        })
    }

    /// Everything the node says from now on: what its store says, and what
    /// only the node knows. What is there already is read from the node.
    pub fn events(&self) -> NodeEvents {
        NodeEvents {
            of_the_store: self.store.events(),
            only_the_node_knows: self.only_the_node_knows.subscribe(),
        }
    }

    /// What whoever was too slow to hear every event hears instead: every
    /// log of the tool's own topics with its length now, and every private
    /// topic as one whose members changed. The versions and the change
    /// requests are read from `versions`, and a short-lived message is only
    /// worth it while fresh.
    pub fn events_to_catch_up(&self) -> Result<Vec<NodeEvent>, StoreError> {
        let mut events = Vec::new();
        for topic in self.list_topics()? {
            for log in self.store.logs.all_logs_for_topic(&topic.id)? {
                events.push(NodeEvent::Store(StoreEvent::LogGrew(NewOperations {
                    topic_id: topic.id,
                    log_id: log.log_id,
                    author: log.author,
                    length: log.length,
                })));
            }
            if self.store.topics.is_private(&topic.topic_type)? {
                events.push(NodeEvent::MembersChanged(topic.id));
            }
        }
        Ok(events)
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
        if let Some(dialing_authors) = &self.dialing_authors {
            dialing_authors.abort();
        }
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
                    log::warn!("Could not tell what the relay holds: {error}");
                    break;
                }
            }
        }
        self.close().await;
    }
}

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

#[cfg(feature = "testing")]
use iroh::EndpointAddr;
use p2panda::{Credentials, RelayUrl, network::MdnsDiscoveryMode, node::AckPolicy};
use p2panda_store::SqliteStore;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::sync::broadcast;
use tool::{Author, Notification, OpHash, Tool, TopicId, api::NewOperations};
use tool_store::{Database, StoreError, StoreEvent, ToolStore, Topic};

use crate::{
    Blobs, NodeEvent, NodeEvents, Relays, SpaceTopic, ToolBlobs, ToolNodeError, ToolTopic,
    VersionsTopic,
    events::KEPT_OF_THE_NODES_OWN,
    open_topic::{OpenTopics, Task},
    p2panda_ids::author,
    peers::dial_authors,
    relay::{NodeRelay, SyncedTopics},
    spaces::ToolSpaces,
    topics::ToolTopics,
};

const DATA_DATABASE: &str = "data.db";
const NETWORK_DATABASE: &str = "network.db";

pub struct ToolNodeConfig {
    pub tool: Arc<Tool>,
    /// What this device knows it is called, until its author's versions
    /// arrive.
    pub name: String,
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
    name: String,
    p2panda: Arc<p2panda::Node>,
    credentials: Credentials,
    pub(crate) store: ToolStore,
    versions: VersionsTopic,
    topics: Arc<ToolTopics>,
    pub(crate) spaces: Arc<ToolSpaces>,
    blobs: ToolBlobs,
    relay: Option<NodeRelay>,
    only_the_node_knows: broadcast::Sender<NodeEvent>,
    /// Only with an iroh relay to dial them through.
    dialing_authors: Option<Task>,
    pool: sqlx::SqlitePool,
}

/// The topics this device is subscribed to in the tool whose node keeps its
/// data in `dir`, read without opening the node.
pub fn subscribed_topics_in(dir: &Path) -> Result<Vec<TopicId>, StoreError> {
    tool_store::subscribed_ids_in(&dir.join(DATA_DATABASE))
}

fn open_store(tool: Arc<Tool>, dir: &Path) -> Result<ToolStore, ToolNodeError> {
    let database = Database::open(&dir.join(DATA_DATABASE)).map_err(ToolNodeError::database)?;
    Ok(ToolStore::new(tool, database)?)
}

async fn open_pool(path: &Path) -> Result<sqlx::SqlitePool, ToolNodeError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await
        .map_err(ToolNodeError::database)?;
    p2panda_store::sqlite::run_pending_migrations(&pool)
        .await
        .map_err(ToolNodeError::database)?;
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
        .map_err(ToolNodeError::spawn)?;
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
            name,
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
        let only_the_node_knows = broadcast::channel(KEPT_OF_THE_NODES_OWN).0;
        // The author's versions first: everything else is validated by them.
        let versions = VersionsTopic::open(&p2panda, &store, blobs.device(), me).await?;
        let topics = Arc::new(ToolTopics {
            open_topics: OpenTopics::default(),
            p2panda: p2panda.clone(),
            store: store.clone(),
            blobs: blobs.device().clone(),
            me,
            events: only_the_node_knows.clone(),
        });
        let spaces = Arc::new(ToolSpaces {
            open_spaces: OpenTopics::default(),
            p2panda: p2panda.clone(),
            logs: logs.clone(),
            store: store.clone(),
            blobs: blobs.device().clone(),
            me,
            events: only_the_node_knows.clone(),
        });
        let relay = relays.map(|relays| {
            let synced = SyncedTopics {
                versions: versions.importer(),
                versions_id: store.tool().versions_topic_id(),
                topics: topics.clone(),
                spaces: spaces.clone(),
            };
            NodeRelay::start(
                relays.operations,
                store.tool().network_id(),
                &logs,
                synced,
                store.events(),
                only_the_node_knows.subscribe(),
            )
        });
        let dialing_authors =
            iroh_relay.map(|url| dial_authors(p2panda.clone(), url, me, store.clone()));
        let node = ToolNode {
            name,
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
            // One topic that does not open keeps none of the others shut.
            if let Err(error) = node.open_subscribed(&topic).await {
                log::warn!("Could not open topic {}: {error}", topic.id());
            }
        }
        Ok(node)
    }

    async fn open_subscribed(&self, topic: &Topic) -> Result<(), ToolNodeError> {
        match topic {
            Topic::Open { .. } => self.topics.open(topic).await.map(drop),
            Topic::Space { .. } => self.spaces.wait_to_join(topic).await.map(drop),
        }
    }

    /// This device's author, as it appears on every operation it signs.
    pub fn author(&self) -> Author {
        author(&self.credentials.verifying_key())
    }

    /// What someone else needs to add this device to a private topic.
    pub async fn key_bundle(&self) -> Result<String, ToolNodeError> {
        // p2panda's node has made the bundle by the time it has started.
        let me = self.p2panda.me().await.map_err(ToolNodeError::space)?;
        Ok(hex::encode(me.to_bytes()))
    }

    /// The tool as this device runs it.
    pub fn tool(&self) -> &Tool {
        self.store.tool()
    }

    /// What its author's newest version has it called, or, until one
    /// arrives, what this device knew it as.
    pub fn name(&self) -> String {
        let newest = self.store.versions.name();
        newest.ok().flatten().unwrap_or_else(|| self.name.clone())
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

    /// What the tool's `notify.js` makes of the operation `hash` in
    /// `topic_id`, once it is valid here: the topic is followed meanwhile,
    /// so the relay brings it. None for one this device wrote, one in a topic
    /// it isn't subscribed to, and one `notify.js` passes over or fails on.
    /// Never resolves while the operation doesn't arrive: the caller sets
    /// how long to wait.
    pub async fn notification_once_valid(
        &self,
        topic_id: &TopicId,
        hash: &OpHash,
    ) -> Result<Option<Notification>, ToolNodeError> {
        // Listening before following, so nothing in between is missed.
        let mut events = self.store.events();
        let subscribed = self.list_topics()?;
        let Some(topic) = subscribed.into_iter().find(|topic| topic.id() == *topic_id) else {
            return Ok(None);
        };
        match topic {
            Topic::Open { .. } => drop(self.topics.open(&topic).await?),
            Topic::Space { .. } => drop(self.spaces.wait_to_join(&topic).await?),
        }
        let me = self.author();
        loop {
            if let Some(op) = self.store.valid_op(topic_id, hash)? {
                if op.written.author == me {
                    return Ok(None);
                }
                return Ok(match self.store.notification(topic_id, &op, &me)? {
                    Ok(notification) => notification,
                    Err(failed) => {
                        log::warn!("{} {failed}", self.name());
                        None
                    }
                });
            }
            if let Err(broadcast::error::RecvError::Closed) = events.recv().await {
                std::future::pending::<()>().await;
            }
        }
    }

    /// Opens the topic of this type and key, the same one on every device.
    pub async fn topic(&self, topic_type: &str, key: &str) -> Result<ToolTopic, ToolNodeError> {
        let topic = self.store.topics.topic(topic_type, key)?;
        self.topics.open(&topic).await
    }

    /// A topic in the open that this device already syncs.
    pub fn open_topic(&self, topic_id: &TopicId) -> Result<ToolTopic, ToolNodeError> {
        let open = self.topics.get(topic_id);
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
    pub fn open_space(&self, topic_id: &TopicId) -> Result<SpaceTopic, ToolNodeError> {
        if let Some(open) = self.spaces.get(topic_id) {
            return Ok(open);
        }
        Err(match self.topics.get(topic_id) {
            Some(_) => ToolNodeError::NotPrivate(*topic_id),
            None => StoreError::UnknownTopic(topic_id.to_string()).into(),
        })
    }

    /// Stops syncing the topic, private or not, and unsubscribes from it:
    /// what this device has of it stays, and nothing more of it arrives.
    /// Handles to it already given out are of a topic that no longer syncs.
    pub async fn leave(&self, topic_id: &TopicId) -> Result<(), ToolNodeError> {
        self.topics.close(topic_id).await;
        self.spaces.close(topic_id).await;
        Ok(self.store.topics.unsubscribe(topic_id)?)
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
            let id = topic.id();
            for log in self.store.logs.all_logs_for_topic(&id)? {
                events.push(NodeEvent::Store(StoreEvent::LogGrew(NewOperations {
                    topic_id: id,
                    log,
                })));
            }
            if let Topic::Space { .. } = topic {
                events.push(NodeEvent::MembersChanged(id));
            }
        }
        Ok(events)
    }

    /// What the tool shows as notifications of the operations a log just
    /// got past the first `known`, as its `notify.js` says, each with the
    /// operation's hash, under which it is recorded as shown: none of this
    /// device's own.
    pub fn notifications(
        &self,
        grown: &NewOperations,
        known: u64,
    ) -> Result<Vec<(OpHash, Notification)>, StoreError> {
        let me = self.author();
        if grown.log.author == me || grown.log.length <= known {
            return Ok(Vec::new());
        }
        let new =
            self.store
                .logs
                .get_log(&grown.topic_id, &grown.log.log_id, known, grown.log.length)?;
        let mut shown = Vec::new();
        for logged in new {
            match self.store.notification(&grown.topic_id, &logged.op, &me)? {
                Ok(notification) => {
                    shown.extend(notification.map(|notification| (logged.op.hash, notification)))
                }
                // The tool's to fix: the operation stands, unannounced.
                Err(failed) => log::warn!("{} {failed}", self.name()),
            }
        }
        Ok(shown)
    }

    /// Where others in the tool's network dial this node.
    #[cfg(feature = "testing")]
    pub async fn endpoint_addr(&self) -> Result<EndpointAddr, ToolNodeError> {
        let endpoint = self.p2panda.endpoint().map_err(ToolNodeError::spawn)?;
        let iroh = endpoint.endpoint().await.map_err(ToolNodeError::spawn)?;
        Ok(iroh.addr())
    }

    /// Tells this node where another one of the tool's network is, as
    /// finding it on the local network would.
    #[cfg(feature = "testing")]
    pub async fn meet_at(&self, addr: EndpointAddr) -> Result<(), ToolNodeError> {
        let met = self.p2panda.insert_node_addr(addr).await;
        met.map_err(ToolNodeError::spawn)
    }

    /// Closes every topic and the connection. The node itself goes away with
    /// the last reference to it, and with it whatever still runs.
    pub async fn close(&self) {
        self.blobs.stop();
        if let Some(relay) = &self.relay {
            relay.stop();
        }
        if let Some(dialing_authors) = &self.dialing_authors {
            dialing_authors.abort();
        }
        self.versions.close().await;
        self.topics.close_all().await;
        self.spaces.close_all().await;
        close_connection(&self.p2panda).await;
        self.pool.close().await;
    }

    /// Closes once the relay holds every operation this device published
    /// and every blob the tool needs that is here, so whoever the tool is
    /// shared with gets it even if the person left right away; after
    /// `limit`, closes anyway and the rest goes next time. Without a relay,
    /// closes at once.
    pub async fn close_once_delivered(&self, limit: Duration) {
        if let Some(relay) = &self.relay {
            let me = self.credentials.verifying_key();
            let deadline = tokio::time::Instant::now() + limit;
            while tokio::time::Instant::now() < deadline {
                match relay.holds_all_of(me).await {
                    Ok(true) if self.blobs.has_nothing_left_to_send().await => break,
                    Ok(_) => tokio::time::sleep(Duration::from_millis(200)).await,
                    Err(error) => {
                        log::warn!("Could not tell what the relay holds: {error}");
                        break;
                    }
                }
            }
        }
        self.close().await;
    }
}

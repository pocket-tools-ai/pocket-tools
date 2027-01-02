use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

#[cfg(feature = "testing")]
use iroh::EndpointAddr;
use p2panda::{Credentials, RelayUrl, network::MdnsDiscoveryMode, node::AckPolicy};
use p2panda_store::SqliteStore;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::sync::{broadcast, watch};
use tool::{
    Author, Notification, Op, OpHash, PreferredLanguages, Tool, TopicId,
    api::{CreateGroupOptions, GrownLog},
};
use tool_store::{Database, StoreError, StoreEvent, ToolStore, Topic};

use crate::{
    Blobs, NodeEvent, NodeEvents, Relays, RequestNews, ToolBlobs, ToolNodeError, ToolTopic,
    VersionsTopic,
    events::NODE_EVENTS_BUFFER,
    open_topic::{OpenTopics, Task},
    p2panda_ids::author,
    peers::dial_authors,
    relay::{NodeRelay, SyncedTopics},
    topics::{NewGroup, ToolTopics, new_private_group_id},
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
    pub dir: PathBuf,
}

pub struct ToolNode {
    p2panda: Arc<p2panda::Node>,
    credentials: Credentials,
    pub(crate) store: ToolStore,
    versions: VersionsTopic,
    pub(crate) topics: Arc<ToolTopics>,
    blobs: ToolBlobs,
    relay: Option<NodeRelay>,
    node_events: broadcast::Sender<NodeEvent>,
    dialing_authors: Option<Task>,
    pool: sqlx::SqlitePool,
}

/// With the tool's node closed. Empty while whoever made it is its only author.
pub fn tool_authors_in(dir: &Path) -> Result<Vec<Author>, StoreError> {
    tool_store::tool_authors_in(&dir.join(DATA_DATABASE))
}

/// With the tool's node closed.
pub fn has_waiting_change_request_in(dir: &Path, author: &Author) -> Result<bool, StoreError> {
    tool_store::has_waiting_change_request_in(&dir.join(DATA_DATABASE), author)
}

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
        // An operation is acknowledged once it went through the tool's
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
        let signed_logs = SqliteStore::from_pool(pool.clone());
        let me = author(&credentials.verifying_key());

        let blob_relay = relays.as_ref().map(|relays| relays.blobs.clone());
        let blobs = ToolBlobs::start(blobs, &store, &p2panda, blob_relay, me).await?;
        let node_events = broadcast::channel(NODE_EVENTS_BUFFER).0;
        // Its authors' versions first: everything else is validated by them.
        let versions = VersionsTopic::open(
            &p2panda,
            &signed_logs,
            &store,
            blobs.blobs_of_every_tool(),
            me,
        )
        .await?;
        let topics = Arc::new(ToolTopics {
            open_topics: OpenTopics::default(),
            p2panda: p2panda.clone(),
            signed_logs: signed_logs.clone(),
            store: store.clone(),
            blobs: blobs.blobs_of_every_tool().clone(),
            me,
            events: node_events.clone(),
        });
        let relay = relays.map(|relays| {
            let synced = SyncedTopics {
                versions: versions.importer(),
                versions_id: store.tool().versions_topic_id(),
                topics: topics.clone(),
            };
            NodeRelay::start(
                relays.operations,
                store.tool().network_id(),
                &signed_logs,
                synced,
                store.events(),
                node_events.subscribe(),
            )
        });
        let dialing_authors =
            iroh_relay.map(|url| dial_authors(p2panda.clone(), url, me, store.clone()));
        let node = ToolNode {
            p2panda,
            credentials,
            store,
            versions,
            topics,
            blobs,
            relay,
            node_events,
            dialing_authors,
            pool,
        };
        for topic in node.store.topics.subscribed()? {
            if let Err(error) = node.topics.open(&topic).await {
                log::warn!("Could not open topic {}: {error}", topic.id());
            }
        }
        Ok(node)
    }

    pub fn author(&self) -> Author {
        author(&self.credentials.verifying_key())
    }

    /// What someone else needs to add this device to a private group.
    pub async fn key_bundle(&self) -> Result<String, ToolNodeError> {
        let me = self.p2panda.me().await.map_err(ToolNodeError::group)?;
        Ok(hex::encode(me.to_bytes()))
    }

    pub fn tool(&self) -> &Tool {
        self.store.tool()
    }

    pub fn versions(&self) -> &VersionsTopic {
        &self.versions
    }

    pub fn blobs(&self) -> &ToolBlobs {
        &self.blobs
    }

    pub fn list_topics(&self) -> Result<Vec<Topic>, StoreError> {
        self.store.topics.subscribed()
    }

    pub fn own_last_op(&self, topic: &TopicId) -> Result<Option<Op>, StoreError> {
        self.store.last_op_of(topic, &self.author())
    }

    /// None for an operation this device wrote, one in a topic it isn't
    /// subscribed to, and one the notification passes over or fails on. Never
    /// resolves while the operation does not arrive: the caller sets how long to
    /// wait.
    pub async fn notification_once_valid(
        &self,
        topic_id: &TopicId,
        hash: &OpHash,
        preferred: &PreferredLanguages,
    ) -> Result<Option<Notification>, ToolNodeError> {
        // Listening before following the topic, so nothing in between is missed.
        let mut events = self.store.events();
        let subscribed = self.list_topics()?;
        let Some(topic) = subscribed.into_iter().find(|topic| topic.id() == *topic_id) else {
            return Ok(None);
        };
        self.topics.open(&topic).await?;
        let me = self.author();
        loop {
            if let Some(op) = self.store.valid_op(topic_id, hash)? {
                if op.written.author == me {
                    return Ok(None);
                }
                return Ok(
                    match self.store.notification(topic_id, &op, &me, preferred)? {
                        Ok(notification) => notification,
                        Err(failed) => {
                            log::warn!("{} {failed}", self.tool().name());
                            None
                        }
                    },
                );
            }
            if let Err(broadcast::error::RecvError::Closed) = events.recv().await {
                std::future::pending::<()>().await;
            }
        }
    }

    /// As `notification_once_valid`, for an operation in the versions topic: what it
    /// asks of this author, or answers to this device.
    pub async fn request_news_once_valid(
        &self,
        hash: OpHash,
    ) -> Result<Option<RequestNews>, ToolNodeError> {
        let mut events = self.store.events();
        loop {
            if let Some(op) = self.store.versions.valid_op(&hash)? {
                return Ok(self.versions().request_news_from(hash, op).await?);
            }
            if let Err(broadcast::error::RecvError::Closed) = events.recv().await {
                std::future::pending::<()>().await;
            }
        }
    }

    pub async fn subscribe_to_open_topic(
        &self,
        topic_type: &str,
        key: &str,
    ) -> Result<ToolTopic, ToolNodeError> {
        let topic = self.store.topics.subscribe_to_open_topic(topic_type, key)?;
        self.topics.open(&topic).await
    }

    pub fn get_open_topic(&self, topic_id: &TopicId) -> Result<ToolTopic, ToolNodeError> {
        let open = self.topics.get(topic_id);
        open.ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()).into())
    }

    pub async fn create_group(
        &self,
        topic_type: &str,
        options: CreateGroupOptions,
    ) -> Result<ToolTopic, ToolNodeError> {
        let group = if options.private {
            NewGroup::Private(new_private_group_id())
        } else {
            NewGroup::Public
        };
        self.topics.create_group(topic_type, group).await
    }

    pub async fn join_group(
        &self,
        topic_type: &str,
        topic_id: TopicId,
    ) -> Result<ToolTopic, ToolNodeError> {
        let topic = self.store.topics.subscribe_to_group(topic_type, topic_id)?;
        self.topics.open(&topic).await
    }

    /// What this device has of the topic stays. Handles already given out are of
    /// a topic that no longer syncs.
    pub async fn unsubscribe_from_topic(&self, topic_id: &TopicId) -> Result<(), ToolNodeError> {
        self.topics.close(topic_id).await;
        Ok(self.store.topics.unsubscribe(topic_id)?)
    }

    /// Each is saved as followed before it opens.
    pub fn open_topics(&self) -> watch::Receiver<BTreeSet<TopicId>> {
        self.topics.open_topics.open_ids()
    }

    pub fn events(&self) -> NodeEvents {
        NodeEvents {
            store_events: self.store.events(),
            node_events: self.node_events.subscribe(),
        }
    }

    /// For whoever was too slow to hear every event. Versions and change requests
    /// are read from `versions`, and a missed short-lived message is no longer
    /// worth telling.
    pub fn events_to_catch_up(&self) -> Result<Vec<NodeEvent>, StoreError> {
        let mut events = Vec::new();
        for topic in self.list_topics()? {
            let id = topic.id();
            for log in self.store.logs.all_logs_for_topic(&id)? {
                events.push(NodeEvent::Store(StoreEvent::LogGrew(GrownLog {
                    topic_id: id,
                    log,
                })));
            }
            if let Topic::Group { .. } = topic {
                events.push(NodeEvent::MembersChanged(id));
            }
        }
        Ok(events)
    }

    /// Of the log's operations past the first `known`.
    pub fn notifications(
        &self,
        grown: &GrownLog,
        known: u64,
        preferred: &PreferredLanguages,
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
            match self
                .store
                .notification(&grown.topic_id, &logged.op, &me, preferred)?
            {
                Ok(notification) => {
                    shown.extend(notification.map(|notification| (logged.op.hash, notification)))
                }
                Err(failed) => log::warn!("{} {failed}", self.tool().name()),
            }
        }
        Ok(shown)
    }

    #[cfg(feature = "testing")]
    pub async fn endpoint_addr(&self) -> Result<EndpointAddr, ToolNodeError> {
        let endpoint = self.p2panda.endpoint().map_err(ToolNodeError::spawn)?;
        let iroh = endpoint.endpoint().await.map_err(ToolNodeError::spawn)?;
        Ok(iroh.addr())
    }

    #[cfg(feature = "testing")]
    pub async fn add_peer_address(&self, addr: EndpointAddr) -> Result<(), ToolNodeError> {
        let met = self.p2panda.insert_node_addr(addr).await;
        met.map_err(ToolNodeError::spawn)
    }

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
        close_connection(&self.p2panda).await;
        self.pool.close().await;
    }

    /// So whoever the tool is shared with gets it even if the person leaves right
    /// away. After `limit`, closes anyway and the rest goes next time.
    pub async fn close_once_delivered(&self, limit: Duration) {
        self.wait_until_relay_has_everything(limit).await;
        self.close().await;
    }

    /// Since the node opened. Those that just came may still be on their way into
    /// `versions`.
    pub async fn wait_until_versions_synced_with_relay(&self) {
        if let Some(relay) = &self.relay {
            relay.wait_until_versions_synced().await;
        }
    }

    pub async fn wait_until_relay_has_everything(&self, limit: Duration) {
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
    }
}

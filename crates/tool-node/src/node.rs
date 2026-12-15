use std::{path::Path, sync::Arc, time::Duration};

use p2panda::{Credentials, RelayUrl, network::MdnsDiscoveryMode, node::AckPolicy};
use p2panda_store::SqliteStore;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::{
    sync::{Mutex, broadcast},
    task::JoinHandle,
};
use tool::{Tool, TopicId};

use crate::{
    Blobs, Database, Envelope, Relays, StoreError, ToolStore, VersionOp,
    blobs::sync::BlobSync,
    blobs::upload::upload_named_in_log,
    envelope::p2panda_topic,
    ephemeral::Ephemeral,
    open_topic::{OpenTopic, OpenTopics},
    peers::Peers,
    relay::sync::{Imports, RelayHooks, RelaySync},
    spaces::OpenSpaces,
    versions::publishing::{takes_in_versions, versions_topic},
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
    pub(crate) p2panda: Arc<p2panda::Node>,
    pub(crate) credentials: Credentials,
    pub(crate) store: ToolStore,
    /// p2panda's own store of the tool's logs, as signed.
    pub(crate) logs: SqliteStore,
    /// Where the tool's author publishes its versions.
    pub(crate) versions: OpenTopic<VersionOp>,
    /// The tool's own topics in the open.
    pub(crate) topics: OpenTopics<Envelope>,
    /// The tool's own private topics.
    pub(crate) spaces: OpenSpaces<Envelope>,
    pub(crate) relay: Option<RelaySync>,
    pub(crate) blob_sync: BlobSync,
    pub(crate) relays: Option<Relays>,
    pub(crate) ephemeral: Ephemeral,
    pub(crate) members_changed: broadcast::Sender<TopicId>,
    /// Serving and fetching blobs, for as long as the node runs.
    tasks: Mutex<Vec<JoinHandle<()>>>,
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
        let me = credentials.verifying_key();
        let peers = iroh_relay.map(|url| Arc::new(Peers::new(p2panda.clone(), url, me)));
        let endpoint = p2panda
            .endpoint()
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let (blob_sync, serving) = BlobSync::start(
            blobs.clone(),
            store.clone(),
            endpoint,
            relays.as_ref().map(|relays| relays.blobs.clone()),
            me.to_hex(),
        )
        .await
        .map_err(ToolNodeError::Spawn)?;
        let fetching = tokio::spawn(blob_sync.clone().fetch_wanted());

        let logs = SqliteStore::from_pool(pool.clone());
        let relay = relays.clone().map(|relays| {
            let (store, blob_relay) = (store.clone(), relays.blobs.clone());
            let hooks = RelayHooks {
                before_upload: Box::new(move |topic, log, from| {
                    let (store, blobs, relay) = (store.clone(), blobs.clone(), blob_relay.clone());
                    Box::pin(async move {
                        upload_named_in_log(&store, &blobs, relay.as_ref(), topic, log, from).await
                    })
                }),
                heard_from: Box::new({
                    let peers = peers.clone();
                    move |author| {
                        let peers = peers.clone();
                        Box::pin(async move {
                            if let Some(peers) = peers {
                                peers.meet(author).await;
                            }
                        })
                    }
                }),
            };
            RelaySync::start(relays.operations, logs.clone(), hooks)
        });
        let ephemeral = Ephemeral::new(store.clone(), me.to_hex());
        let members_changed = broadcast::channel(MEMBER_CHANGES_KEPT).0;
        // The author's versions first: everything else is validated by them.
        let versions_topic = versions_topic(store.versions_topic_id());
        let (versions_ephemeral, listening) =
            ephemeral.listen(&p2panda, &versions_topic, None).await?;
        let versions = OpenTopic::open(
            &p2panda,
            versions_topic.id,
            takes_in_versions(store.clone(), blob_sync.clone()),
            versions_ephemeral,
            listening,
        )
        .await?;
        if let Some(relay) = &relay {
            relay.add(p2panda_topic(&versions_topic.id), versions.importer());
        }
        let node = ToolNode {
            p2panda,
            credentials,
            store,
            logs,
            versions,
            topics: OpenTopics::default(),
            spaces: OpenSpaces::default(),
            relay,
            blob_sync,
            relays,
            ephemeral,
            members_changed,
            tasks: Mutex::new(vec![serving, fetching]),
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
            node.open_topic(&topic).await?;
        }
        Ok(node)
    }

    /// This device's author, as it appears on every operation it signs.
    pub fn author(&self) -> String {
        self.credentials.verifying_key().to_hex()
    }

    pub fn store(&self) -> &ToolStore {
        &self.store
    }

    /// From now on the topic is kept in step with the relay too, if there
    /// is one.
    pub(crate) fn relay_topic(&self, topic_id: TopicId, importer: impl Imports + 'static) {
        if let Some(relay) = &self.relay {
            relay.add(p2panda_topic(&topic_id), importer);
        }
    }

    /// Closes every topic and the connection. The node itself goes away with
    /// the last reference to it.
    pub async fn close(&self) {
        for task in self.tasks.lock().await.drain(..) {
            task.abort();
        }
        if let Some(relay) = &self.relay {
            relay.stop();
        }
        self.versions.close().await;
        for open in self.topics.take_all().await {
            open.close().await;
        }
        for open in self.spaces.take_all().await {
            open.close().await;
        }
        close_connection(&self.p2panda).await;
        self.pool.close().await;
    }
}

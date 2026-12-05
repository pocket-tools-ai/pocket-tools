use std::{collections::HashMap, path::Path, str::FromStr, time::Duration};

use p2panda::{
    Credentials, Topic,
    network::MdnsDiscoveryMode,
    node::AckPolicy,
    streams::{StreamEvent, StreamFrom, StreamPublisher, StreamSubscription},
};
use serde_json::Value;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::{sync::Mutex, task::JoinHandle};
use tokio_stream::StreamExt;

use crate::{NodeError, Op, ToolData, processors::Envelope};

#[derive(thiserror::Error, Debug)]
pub enum NetworkError {
    #[error("the tool's network could not start: {0}")]
    Spawn(String),
    #[error("the tool's database could not be opened: {0}")]
    Database(String),
    #[error("the operation could not be published: {0}")]
    Publish(String),
    #[error(transparent)]
    Node(#[from] NodeError),
}

/// The p2panda node of one tool, running while the tool is open. Everything it
/// receives goes through the tool's rules before anyone sees it.
pub struct ToolNetwork {
    p2panda: p2panda::Node,
    data: ToolData,
    author: String,
    publishers: Mutex<HashMap<String, StreamPublisher<Envelope>>>,
    followers: Mutex<Vec<JoinHandle<()>>>,
}

fn network_id(data: &ToolData) -> Result<[u8; 32], NetworkError> {
    let bytes = blake3::Hash::from_hex(data.network_id())
        .map_err(|error| NetworkError::Spawn(error.to_string()))?;
    Ok(*bytes.as_bytes())
}

fn p2panda_topic(topic_ref: &str) -> Result<Topic, NodeError> {
    let bytes = blake3::Hash::from_hex(topic_ref)
        .map_err(|_| NodeError::UnknownTopic(topic_ref.to_string()))?;
    Ok(Topic::from(*bytes.as_bytes()))
}

async fn open_database(path: &Path, key: &[u8; 32]) -> Result<sqlx::SqlitePool, NetworkError> {
    let key_hex: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
    let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))
        .map_err(|error| NetworkError::Database(error.to_string()))?
        .create_if_missing(true)
        // Plain text sits in here too, so the file is encrypted like ours.
        .pragma("key", format!("\"x'{key_hex}'\""))
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await
        .map_err(|error| NetworkError::Database(error.to_string()))?;
    p2panda_store::sqlite::run_pending_migrations(&pool)
        .await
        .map_err(|error| NetworkError::Database(error.to_string()))?;
    Ok(pool)
}

impl ToolNetwork {
    /// Opens the tool's network and looks for others in it.
    pub async fn open(
        data: ToolData,
        credentials: Credentials,
        database: &Path,
        database_key: &[u8; 32],
    ) -> Result<Self, NetworkError> {
        let builder = Self::builder(&data, &credentials, database, database_key)
            .await?
            .mdns_mode(MdnsDiscoveryMode::Active);
        Self::spawn(builder, data, credentials).await
    }

    /// Opens the tool's network without connecting to anyone: for tests, and
    /// for catching up from a mailbox in the background.
    pub async fn open_offline(
        data: ToolData,
        credentials: Credentials,
        database: &Path,
        database_key: &[u8; 32],
    ) -> Result<Self, NetworkError> {
        let builder = Self::builder(&data, &credentials, database, database_key)
            .await?
            .offline();
        Self::spawn(builder, data, credentials).await
    }

    async fn builder(
        data: &ToolData,
        credentials: &Credentials,
        database: &Path,
        database_key: &[u8; 32],
    ) -> Result<p2panda::NodeBuilder, NetworkError> {
        Ok(p2panda::Node::builder()
            .network_id(network_id(data)?)
            .credentials(credentials.clone())
            .database_pool(open_database(database, database_key).await?)
            // An operation counts as handled once it went through the tool's
            // rules, not as soon as p2panda hands it over.
            .ack_policy(AckPolicy::Explicit))
    }

    async fn spawn(
        builder: p2panda::NodeBuilder,
        data: ToolData,
        credentials: Credentials,
    ) -> Result<Self, NetworkError> {
        let author = credentials.verifying_key().to_hex();
        let p2panda = builder
            .spawn()
            .await
            .map_err(|error| NetworkError::Spawn(error.to_string()))?;

        let network = ToolNetwork {
            p2panda,
            data,
            author,
            publishers: Mutex::new(HashMap::new()),
            followers: Mutex::new(Vec::new()),
        };
        for topic in network.data.followed_topics()? {
            network.follow(&topic.topic_ref).await?;
        }
        Ok(network)
    }

    /// This device's author, as it appears on every operation it signs.
    pub fn author(&self) -> &str {
        &self.author
    }

    pub fn data(&self) -> &ToolData {
        &self.data
    }

    /// Follows the topic of this type and key, the same one on every device.
    pub async fn topic(&self, topic_type: &str, key: &str) -> Result<crate::Topic, NetworkError> {
        let topic = self.data.topic(topic_type, key)?;
        self.follow(&topic.topic_ref).await?;
        Ok(topic)
    }

    async fn follow(&self, topic_ref: &str) -> Result<(), NetworkError> {
        let mut publishers = self.publishers.lock().await;
        if publishers.contains_key(topic_ref) {
            return Ok(());
        }
        let (publisher, subscription) = self
            .p2panda
            .stream_from::<Envelope>(p2panda_topic(topic_ref)?, StreamFrom::Frontier, None)
            .await
            .map_err(|error| NetworkError::Spawn(error.to_string()))?;
        publishers.insert(topic_ref.to_string(), publisher);
        let follower = tokio::spawn(take_in(
            self.data.clone(),
            topic_ref.to_string(),
            subscription,
        ));
        self.followers.lock().await.push(follower);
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
    ) -> Result<String, NetworkError> {
        let deps = self
            .data
            .prepare(topic_ref, &self.author, op_type, &payload, refs)?;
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
            .map_err(|error| NetworkError::Publish(error.to_string()))?;
        let hash = published.hash().to_hex();
        drop(publishers);
        self.data.wait_until_final(&hash).await;
        Ok(hash)
    }

    pub async fn close(self) {
        for follower in self.followers.lock().await.drain(..) {
            follower.abort();
        }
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

/// Hands every operation p2panda delivers for the topic to the tool's rules,
/// then tells p2panda it has been dealt with.
async fn take_in(
    data: ToolData,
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

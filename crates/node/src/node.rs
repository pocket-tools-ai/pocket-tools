use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use futures_core::Stream;
use sandbox::Sandbox;
use schema::JsonSchema;
use serde_json::{Value, json};
use tokio::sync::watch;
use tool::{Tool, UnknownOpType};

use crate::{
    Op, Status, Store, StoreError, Topic,
    processors::{self, dependencies::Verdict},
};

/// Why a processor refused an operation.
#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error(transparent)]
    Dependencies(#[from] processors::dependencies::Rejection),
    #[error(transparent)]
    Schema(#[from] processors::schema::Rejection),
    #[error(transparent)]
    Validation(#[from] processors::validation::Rejection),
}

#[derive(thiserror::Error, Debug)]
pub enum NodeError {
    #[error("there is no topic {0} in this tool")]
    UnknownTopic(String),
    #[error(transparent)]
    UnknownTopicType(#[from] UnknownOpType),
    #[error("the tool's rules refuse it: {0}")]
    Rejected(#[from] Rejection),
    #[error(transparent)]
    Store(#[from] StoreError),
}

struct Shared {
    store: Mutex<Store>,
    schema: Arc<dyn JsonSchema + Send + Sync>,
    sandbox: Arc<dyn Sandbox + Send + Sync>,
    /// Counts writes, so readers know when to look at the store again.
    writes: watch::Sender<u64>,
}

impl Shared {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn announce_write(&self) {
        self.writes.send_modify(|count| *count += 1);
    }
}

#[derive(Clone)]
pub struct Node {
    shared: Arc<Shared>,
}

impl Node {
    pub fn open(
        database: &Path,
        key: &[u8; 32],
        schema: Arc<dyn JsonSchema + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
    ) -> Result<Self, StoreError> {
        Ok(Self::with_store(
            Store::open(database, key)?,
            schema,
            sandbox,
        ))
    }

    pub fn with_store(
        store: Store,
        schema: Arc<dyn JsonSchema + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
    ) -> Self {
        Node {
            shared: Arc::new(Shared {
                store: Mutex::new(store),
                schema,
                sandbox,
                writes: watch::channel(0).0,
            }),
        }
    }

    /// The data of one tool on this device. Tools with the same rules share
    /// it, however different they look.
    pub fn tool(&self, tool: Arc<Tool>) -> ToolData {
        ToolData {
            network: tool.network_id().to_hex().to_string(),
            tool,
            shared: self.shared.clone(),
        }
    }
}

#[derive(Clone)]
pub struct ToolData {
    network: String,
    tool: Arc<Tool>,
    shared: Arc<Shared>,
}

impl ToolData {
    /// The topic of this type with this key, the same one on every device
    /// that has the tool, which this device then follows.
    pub fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, NodeError> {
        if !self.tool.topic_types.contains_key(topic_type) {
            return Err(UnknownOpType::TopicType(topic_type.to_string()).into());
        }
        let topic = Topic {
            topic_ref: crate::topic_ref(&self.network, topic_type, key),
            topic_type: topic_type.to_string(),
            key: key.to_string(),
        };
        let store = self.shared.store();
        let already_followed = store.topic_type(&self.network, &topic.topic_ref)?.is_some();
        store.insert_topic(&self.network, &topic)?;
        drop(store);
        if !already_followed {
            self.shared.announce_write();
        }
        Ok(topic)
    }

    /// Publishes an operation as this device's author. `refs` are operations
    /// this one is about; the topic's current heads are added to them.
    pub fn create_operation(
        &self,
        topic: &str,
        op_type: &str,
        payload: Value,
        refs: Vec<String>,
    ) -> Result<String, NodeError> {
        let store = self.shared.store();
        if store.topic_type(&self.network, topic)?.is_none() {
            return Err(NodeError::UnknownTopic(topic.to_string()));
        }
        let author = store.author()?;
        let seq = store.log_len(topic, &author)?;
        let mut deps = refs;
        for head in store.heads(&self.network, topic)? {
            if !deps.contains(&head) {
                deps.push(head);
            }
        }
        let timestamp = now_micros();
        let hash = blake3::hash(
            json!([topic, author, seq, timestamp, op_type, payload, deps])
                .to_string()
                .as_bytes(),
        )
        .to_hex()
        .to_string();
        let op = Op {
            hash: hash.clone(),
            author,
            timestamp,
            op_type: op_type.to_string(),
            payload,
            deps,
        };

        // An operation made here takes the same path as one from a peer; a
        // refused one never leaves this device, so it is not kept either.
        store.insert_received(&self.network, topic, seq, &op)?;
        let mut rejections = self.run_processors(&store)?;
        if store.op(&self.network, &hash)?.map(|stored| stored.status) != Some(Status::Valid) {
            store.delete_op(&hash)?;
        }
        drop(store);
        self.shared.announce_write();
        match rejections.remove(&hash) {
            Some(rejection) => Err(rejection.into()),
            None => Ok(hash),
        }
    }

    /// Takes in an operation another author published, in whatever order it
    /// arrives. It shows up in the streams once the processors accept it.
    pub fn receive(&self, topic: &str, seq: u64, op: &Op) -> Result<(), NodeError> {
        let store = self.shared.store();
        // A topic is only followed after working its id out from its type and
        // key, so an operation can't make a topic count as another type.
        if store.topic_type(&self.network, topic)?.is_none() {
            return Err(NodeError::UnknownTopic(topic.to_string()));
        }
        store.insert_received(&self.network, topic, seq, op)?;
        self.run_processors(&store)?;
        drop(store);
        self.shared.announce_write();
        Ok(())
    }

    /// Pushes every received operation as far as it can go, again and again
    /// while that lets others move: one becoming final can free those waiting
    /// on it.
    fn run_processors(&self, store: &Store) -> Result<HashMap<String, Rejection>, NodeError> {
        let mut rejections = HashMap::new();
        loop {
            let mut any_became_final = false;
            for hash in store.received(&self.network)? {
                let Some(rejection) = self.process(store, &hash)? else {
                    continue;
                };
                any_became_final = true;
                if let Err(rejection) = rejection {
                    rejections.insert(hash, rejection);
                }
            }
            if !any_became_final {
                return Ok(rejections);
            }
        }
    }

    /// `None` while the operation still waits for what it depends on.
    fn process(
        &self,
        store: &Store,
        hash: &str,
    ) -> Result<Option<Result<(), Rejection>>, NodeError> {
        let Some(received) = store.op(&self.network, hash)? else {
            return Ok(None);
        };
        match processors::dependencies::process(store, &self.network, &received)? {
            Verdict::Waiting => return Ok(None),
            Verdict::Rejected(rejection) => return Ok(Some(Err(rejection.into()))),
            Verdict::Ready => {}
        }
        let Some(topic_type) = store.topic_type(&self.network, &received.topic)? else {
            return Ok(None);
        };
        let schema = self.shared.schema.as_ref();
        if let Err(rejection) =
            processors::schema::process(store, &self.tool, schema, &topic_type, &received)?
        {
            return Ok(Some(Err(rejection.into())));
        }
        let sandbox = self.shared.sandbox.as_ref();
        let validated = processors::validation::process(
            store,
            &self.tool,
            sandbox,
            &self.network,
            &topic_type,
            &received,
        )?;
        Ok(Some(validated.map_err(Rejection::from)))
    }

    /// The tool's topics, sent whole each time the list changes.
    pub fn topics(&self) -> impl Stream<Item = Vec<Topic>> + Send + use<> {
        let network = self.network.clone();
        replaced_on_write(self.shared.clone(), move |store| store.topics(&network))
    }

    /// Who has published in the topic, sent whole each time the list changes.
    pub fn authors(&self, topic: &str) -> impl Stream<Item = Vec<String>> + Send + use<> {
        let (network, topic) = (self.network.clone(), topic.to_string());
        replaced_on_write(self.shared.clone(), move |store| {
            store.authors(&network, &topic)
        })
    }

    /// One author's valid operations in a topic: first everything there is,
    /// then only what was added since the previous item.
    pub fn log(&self, topic: &str, author: &str) -> impl Stream<Item = Vec<Op>> + Send + use<> {
        let shared = self.shared.clone();
        let (network, topic, author) =
            (self.network.clone(), topic.to_string(), author.to_string());
        // Subscribed before the first read, so a write in between is not missed.
        let mut writes = shared.writes.subscribe();
        async_stream::stream! {
            let mut next_seq = 0;
            let mut sent_snapshot = false;
            loop {
                let added = shared
                    .store()
                    .log_from(&network, &topic, &author, next_seq)
                    .unwrap_or_default();
                if let Some((newest_seq, _)) = added.last() {
                    next_seq = newest_seq + 1;
                }
                if !added.is_empty() || !sent_snapshot {
                    sent_snapshot = true;
                    yield added.into_iter().map(|(_, op)| op).collect();
                }
                if writes.changed().await.is_err() {
                    break;
                }
            }
        }
    }

    pub fn delete(&self) -> Result<(), NodeError> {
        self.shared.store().delete_network(&self.network)?;
        self.shared.announce_write();
        Ok(())
    }
}

/// For short values with no position to resume from: reads again after every
/// write and yields when the answer differs.
fn replaced_on_write<T>(
    shared: Arc<Shared>,
    read: impl Fn(&Store) -> Result<T, StoreError> + Send + 'static,
) -> impl Stream<Item = T> + Send
where
    T: PartialEq + Clone + Default + Send + 'static,
{
    let mut writes = shared.writes.subscribe();
    async_stream::stream! {
        let mut last_sent: Option<T> = None;
        loop {
            let current = read(&shared.store()).unwrap_or_default();
            if last_sent.as_ref() != Some(&current) {
                last_sent = Some(current.clone());
                yield current;
            }
            if writes.changed().await.is_err() {
                break;
            }
        }
    }
}

fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_micros() as u64)
        .unwrap_or_default()
}

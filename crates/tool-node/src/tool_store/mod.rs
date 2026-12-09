mod processing;
mod snapshot;
mod streams;

pub use snapshot::{
    MAX_SNAPSHOT_HEADS, MAX_SNAPSHOT_TOPICS, MigrationTrial, SnapshotRead, SnapshotTopic,
    check_size as check_snapshot_size,
};

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;
use tool::{Origin, Tool, TopicId};

use crate::{Database, NodeError, Op, Rejection, Topic, migration::MigrationGate, processors};

/// Everything one author published in a topic that the rules accepted,
/// oldest first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Log {
    pub author: String,
    pub ops: Vec<Op>,
}

/// One tool's data on this device: its topics and operations, judged by its
/// rules.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct ToolStore {
    tool: Arc<Tool>,
    database: Arc<Mutex<Database>>,
    /// Counts writes, so readers know when to look again.
    writes: Arc<watch::Sender<u64>>,
    /// What this network accepts as carried over from an older version.
    migration: Arc<MigrationGate>,
}

impl ToolStore {
    pub fn new(tool: Arc<Tool>, database: Database) -> Result<Self, NodeError> {
        Self::with_migration(tool, database, MigrationGate::default())
    }

    /// A store that accepts what `migration` says was carried over from the
    /// network of an older version.
    pub fn with_migration(
        tool: Arc<Tool>,
        database: Database,
        migration: MigrationGate,
    ) -> Result<Self, NodeError> {
        let store = ToolStore {
            tool,
            database: Arc::new(Mutex::new(database)),
            writes: Arc::new(watch::channel(0).0),
            migration: Arc::new(migration),
        };
        // The app may have stopped with operations half processed.
        store.run_processors(&store.database())?;
        Ok(store)
    }

    fn database(&self) -> MutexGuard<'_, Database> {
        self.database
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn migration_gate(&self) -> Arc<MigrationGate> {
        self.migration.clone()
    }

    fn announce_write(&self) {
        self.writes.send_modify(|count| *count += 1);
    }

    /// The topic of this type with this key, the same one on every device
    /// that has the tool, which this device then subscribes to.
    pub fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, NodeError> {
        if self.is_private(topic_type) {
            return Err(NodeError::PrivateTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic {
            id: self.tool.topic_id(topic_type, key)?,
            topic_type: topic_type.to_string(),
            key: key.to_string(),
        })
    }

    /// The private topic of this type that p2panda knows as `topic_id`,
    /// which this device then subscribes to.
    pub fn space(&self, topic_type: &str, topic_id: TopicId) -> Result<Topic, NodeError> {
        if !self.is_private(topic_type) {
            return Err(NodeError::PublicTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic {
            id: topic_id,
            topic_type: topic_type.to_string(),
            key: String::new(),
        })
    }

    pub fn is_private(&self, topic_type: &str) -> bool {
        self.tool
            .topic_types
            .get(topic_type)
            .is_some_and(|topic_type| topic_type.private)
    }

    fn subscribe(&self, topic: Topic) -> Result<Topic, NodeError> {
        let database = self.database();
        let already_subscribed = database.topic_type(&topic.id)?.is_some();
        database.insert_topic(&topic)?;
        drop(database);
        if !already_subscribed {
            self.announce_write();
        }
        Ok(topic)
    }

    /// Checks what `author` is about to publish against the tool's rules,
    /// before it is signed, and returns the operations it should depend on:
    /// the topic's current heads. Whatever the payload refers to is valid on
    /// this device, so it is reachable from them.
    pub fn prepare(
        &self,
        topic: &TopicId,
        author: &str,
        op_type: &str,
        payload: &Value,
        origin: Option<&Origin>,
    ) -> Result<Vec<String>, NodeError> {
        let database = self.database();
        let subscribed = database
            .topic(topic)?
            .ok_or_else(|| NodeError::UnknownTopic(topic.to_string()))?;
        let topic_type = subscribed.topic_type;
        // What a migration carries over builds only on what the owner carried
        // over before it, as when it was tried: anyone writing into the new
        // network first can't change what it is judged against.
        let deps = match origin {
            Some(_) => database.latest_by(topic, author)?.into_iter().collect(),
            None => database.heads(topic)?,
        };
        self.tool
            .validate_schema(&topic_type, op_type, payload)
            .map_err(Rejection::from)?;
        let draft = Op {
            hash: String::new(),
            author: author.to_string(),
            timestamp: now_micros(),
            op_type: op_type.to_string(),
            payload: payload.clone(),
            deps: deps.clone(),
            origin: origin.cloned(),
        };
        self.migration
            .check(&database, topic, &draft)
            .map_err(Rejection::from)?;
        let causal_past = processors::CausalPast {
            database: &database,
            deps: &draft.deps,
            topic_key: Some(subscribed.key),
        };
        self.tool
            .validate_rules(&topic_type, &draft, &causal_past)
            .map_err(Rejection::from)?;
        Ok(deps)
    }

    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    /// The type of a topic this device is subscribed to.
    pub fn topic_type(&self, topic: &TopicId) -> Result<Option<String>, NodeError> {
        Ok(self.database().topic_type(topic)?)
    }

    /// Every author's log in the topic, as they are now.
    pub fn logs(&self, topic: &TopicId) -> Result<Vec<Log>, NodeError> {
        self.logs_since(topic, &mut HashMap::new())
    }

    /// What each author added from the sequence number in `next_seqs` on,
    /// moving each past what it returns. A valid log has no gaps: whatever
    /// builds on a refused operation is refused too.
    fn logs_since(
        &self,
        topic: &TopicId,
        next_seqs: &mut HashMap<String, u64>,
    ) -> Result<Vec<Log>, NodeError> {
        let database = self.database();
        let mut logs = Vec::new();
        for author in database.authors(topic)? {
            let from = next_seqs.get(&author).copied().unwrap_or(0);
            let added = database.log_from(topic, &author, from)?;
            let Some((newest_seq, _)) = added.last() else {
                continue;
            };
            next_seqs.insert(author.clone(), newest_seq + 1);
            logs.push(Log {
                author,
                ops: added.into_iter().map(|(_, op)| op).collect(),
            });
        }
        Ok(logs)
    }

    /// The topics this device is subscribed to in this tool, as they are now.
    pub fn topics(&self) -> Result<Vec<Topic>, NodeError> {
        Ok(self.database().topics()?)
    }

    /// Takes in an operation another author published, in whatever order it
    /// arrives. It shows up in the streams once the processors accept it.
    pub fn receive(&self, topic: &TopicId, seq: u64, op: &Op) -> Result<(), NodeError> {
        let database = self.database();
        // A topic is only subscribed to after working its id out from its type and
        // key, so an operation can't make a topic count as another type.
        if database.topic_type(topic)?.is_none() {
            return Err(NodeError::UnknownTopic(topic.to_string()));
        }
        database.insert_received(topic, seq, op)?;
        self.run_processors(&database)?;
        drop(database);
        self.announce_write();
        Ok(())
    }
}

fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_micros() as u64)
        .unwrap_or_default()
}

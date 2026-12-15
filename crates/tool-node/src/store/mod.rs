mod database;
mod status;
pub mod validation;

pub use database::{Database, DatabaseError, StoredOp};
pub use status::Status;

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;
use tokio::sync::broadcast;
use tool::{
    BlobHash, Genesis, Tool, TopicId, UnknownOpType, VERSIONS_TOPIC_TYPE,
    api::{Log, LoggedOp, NewOperations, TopicLog, log_author},
};

use crate::{
    NodeError, Op, Rejection, Topic,
    versions::{self, VersionsEvent},
};

/// Past these, whoever listens too slowly misses some: it then reads every
/// log's length again.
const NEW_OPERATIONS_KEPT: usize = 1024;

/// One tool's data on this device: its topics and operations, validated by
/// its rules. Whatever becomes valid is announced.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct ToolStore {
    pub(crate) tool: Arc<Tool>,
    database: Arc<Mutex<Database>>,
    new_operations: broadcast::Sender<NewOperations>,
    pub(crate) versions_events: broadcast::Sender<VersionsEvent>,
}

impl ToolStore {
    /// The store of a tool that is someone's: one that is nobody's yet has
    /// no author to publish its versions, and so no data.
    pub fn new(tool: Arc<Tool>, database: Database) -> Result<Self, NodeError> {
        if tool.genesis().is_none() {
            return Err(NodeError::NobodysTool);
        }
        let store = ToolStore {
            tool,
            database: Arc::new(Mutex::new(database)),
            new_operations: broadcast::channel(NEW_OPERATIONS_KEPT).0,
            versions_events: versions::events_channel(),
        };
        store.database().insert_topic(&store.versions_topic())?;
        // The app may have stopped with operations half validated, or come
        // back with a newer bundle, whose rules some were waiting for.
        // Nobody listens yet: what becomes valid here is read like the rest.
        store.validate_pending(&store.database())?;
        Ok(store)
    }

    pub fn tool(&self) -> &Tool {
        &self.tool
    }

    pub(crate) fn genesis(&self) -> &Genesis {
        self.tool
            .genesis()
            .expect("a store is only made for a tool that is someone's")
    }

    pub(crate) fn database(&self) -> MutexGuard<'_, Database> {
        self.database
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The topic where the tool's author publishes its versions.
    pub fn versions_topic(&self) -> Topic {
        Topic {
            id: self.tool.versions_topic_id(),
            topic_type: VERSIONS_TOPIC_TYPE.to_string(),
            key: String::new(),
        }
    }

    /// The topic of this type with this key, the same one on every device
    /// that has the tool, which this device then subscribes to.
    pub fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, NodeError> {
        if self.is_private(topic_type)? {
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
        if !self.is_private(topic_type)? {
            return Err(NodeError::PublicTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic {
            id: topic_id,
            topic_type: topic_type.to_string(),
            key: String::new(),
        })
    }

    /// Whether topics of this type are private, by today's rules: a type
    /// they don't have is unknown, whatever earlier rules said. The versions
    /// topic is open to whoever has the tool.
    pub fn is_private(&self, topic_type: &str) -> Result<bool, NodeError> {
        if topic_type == VERSIONS_TOPIC_TYPE {
            return Ok(false);
        }
        self.tool
            .is_private(topic_type)
            .ok_or_else(|| UnknownOpType::TopicType(topic_type.to_string()).into())
    }

    fn subscribe(&self, topic: Topic) -> Result<Topic, NodeError> {
        self.database().insert_topic(&topic)?;
        Ok(topic)
    }

    /// The type of a topic this device is subscribed to.
    pub fn topic_type(&self, topic: &TopicId) -> Result<Option<String>, NodeError> {
        Ok(self.database().topic_type(topic)?)
    }

    /// The tool's own topics this device is subscribed to, as they are now:
    /// those of a type today's rules have. One of a type they dropped can't
    /// be opened any more, so it is not one of the tool's.
    pub fn topics(&self) -> Result<Vec<Topic>, NodeError> {
        let mut topics = self.database().topics()?;
        topics.retain(|topic| self.tool.topic_types.contains_key(&topic.topic_type));
        Ok(topics)
    }

    /// Validates what `author` is about to publish against the tool's rules,
    /// before it is signed, and returns the operations it should depend on:
    /// the topic's current heads. It is written under the rules of the
    /// bundle this device runs.
    /// Whatever the payload refers to is valid on this device, so it is
    /// reachable from them.
    pub fn prepare(
        &self,
        topic: &TopicId,
        author: &str,
        op_type: &str,
        payload: &Value,
        blobs: &[BlobHash],
    ) -> Result<Vec<String>, NodeError> {
        let database = self.database();
        let topic_type = database
            .topic_type(topic)?
            .ok_or_else(|| NodeError::UnknownTopic(topic.to_string()))?;
        // A tool writes in its own topics only: its versions are the app's
        // to publish.
        if topic_type == VERSIONS_TOPIC_TYPE {
            return Err(NodeError::UnknownTopic(topic.to_string()));
        }
        if !self.can_write_in(&database)? {
            return Err(NodeError::NoVersion);
        }
        let deps = database.heads(topic)?;
        let draft = Op {
            hash: String::new(),
            author: author.to_string(),
            timestamp: now_micros(),
            op_type: op_type.to_string(),
            payload: payload.clone(),
            deps: deps.clone(),
            blobs: blobs.to_vec(),
            rules: self.tool.rules_hash().to_string(),
        };
        let causal_past = validation::CausalPast {
            database: &database,
            deps: &draft.deps,
        };
        self.tool
            .validate(&topic_type, &draft, &causal_past)
            .map_err(Rejection::from)?;
        Ok(deps)
    }

    /// Takes in an operation, whoever published it and in whatever order it
    /// arrives, and validates everything that was waiting for it. What
    /// becomes valid is announced. An operation this device already has
    /// changes nothing.
    pub fn receive(&self, topic: &TopicId, seq: u64, op: &Op) -> Result<(), NodeError> {
        let became_valid = {
            let database = self.database();
            // A topic is only subscribed to after working its id out from its
            // type and key, so an operation can't make a topic count as
            // another type.
            if database.topic_type(topic)?.is_none() {
                return Err(NodeError::UnknownTopic(topic.to_string()));
            }
            database.insert_received(topic, seq, op)?;
            self.validate_pending(&database)?
        };
        let versions_topic = self.tool.versions_topic_id();
        // A log that got several is told once, with the length it has now.
        let mut grown: Vec<NewOperations> = Vec::new();
        for stored in became_valid {
            // Nobody may be listening.
            if stored.topic == versions_topic {
                if let Some(event) = versions::event(stored) {
                    let _ = self.versions_events.send(event);
                }
                continue;
            }
            let now = new_operations(&stored);
            match grown
                .iter_mut()
                .find(|log| log.topic_id == now.topic_id && log.log_id == now.log_id)
            {
                Some(log) => log.length = log.length.max(now.length),
                None => grown.push(now),
            }
        }
        for log in grown {
            let _ = self.new_operations.send(log);
        }
        Ok(())
    }

    /// Each log of the tool's own topics that gets new valid operations from
    /// now on, with its length then. What is there already is read with
    /// `all_logs_for_topic`.
    pub fn new_operations(&self) -> broadcast::Receiver<NewOperations> {
        self.new_operations.subscribe()
    }

    /// Every author's log in the topic, as they are now.
    pub fn logs(&self, topic: &TopicId) -> Result<Vec<Log>, NodeError> {
        let database = self.database();
        let mut logs = Vec::new();
        for author in database.authors(topic)? {
            let ops = database.log_from(topic, &author, 0)?;
            logs.push(Log {
                author,
                ops: ops.into_iter().map(|(_, op)| op).collect(),
            });
        }
        Ok(logs)
    }

    /// Every log of the topic with its length. A valid log has no gaps:
    /// whatever builds on a refused operation is refused too, so an
    /// operation's position in its log is its sequence number.
    pub fn all_logs_for_topic(&self, topic: &TopicId) -> Result<Vec<TopicLog>, NodeError> {
        let lengths = self.database().log_lengths()?;
        Ok(lengths
            .into_iter()
            .filter(|(of_topic, _, _)| of_topic == topic)
            .map(|(_, author, length)| TopicLog::of_author(&author, length))
            .collect())
    }

    /// The log's operations at positions `start` up to, not including, `end`.
    pub fn get_log(
        &self,
        topic: &TopicId,
        log_id: &str,
        start: u64,
        end: u64,
    ) -> Result<Vec<LoggedOp>, NodeError> {
        let ops = self
            .database()
            .log_range(topic, log_author(log_id), start, end)?;
        Ok(logged(ops))
    }

    /// The log's operations whose timestamp is `start` or later and before
    /// `end`, in the log's order. Without a bound, that side is open.
    pub fn get_log_by_timestamp(
        &self,
        topic: &TopicId,
        log_id: &str,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, NodeError> {
        let ops = self
            .database()
            .log_between_timestamps(topic, log_author(log_id), start, end)?;
        Ok(logged(ops))
    }

    /// Whether an operation the rules have not refused names the blob: only
    /// those are served.
    pub fn names_blob(&self, blob: &BlobHash) -> Result<bool, NodeError> {
        Ok(self.database().names_blob(blob)?)
    }

    /// The topic of an operation that names the blob, if one does.
    pub fn topic_naming_blob(&self, blob: &BlobHash) -> Result<Option<TopicId>, NodeError> {
        Ok(self.database().topic_naming_blob(blob)?)
    }

    /// Every valid operation that names blobs, with its topic and the
    /// topic's type.
    pub fn ops_naming_blobs(&self) -> Result<Vec<(TopicId, String, Op)>, NodeError> {
        let database = self.database();
        let mut named = Vec::new();
        for stored in database.naming_blobs()? {
            if let Some(topic_type) = database.topic_type(&stored.topic)? {
                named.push((stored.topic, topic_type, stored.op));
            }
        }
        Ok(named)
    }

    /// The blobs each of the author's operations in the topic names, from
    /// `from` on, up to the first this device does not have.
    pub fn blobs_in_log(
        &self,
        topic: &TopicId,
        author: &str,
        from: u64,
    ) -> Result<Vec<(u64, Vec<BlobHash>)>, NodeError> {
        let database = self.database();
        let mut named = Vec::new();
        let mut seq = from;
        while let Some(op) = database.op_in_log(topic, author, seq)? {
            named.push((seq, op.blobs));
            seq += 1;
        }
        Ok(named)
    }

    /// What kind of bytes a blob this device stored holds, as the tool said.
    pub fn blob_type(&self, blob: &BlobHash) -> Result<Option<String>, NodeError> {
        Ok(self.database().blob_type(blob)?)
    }

    pub fn set_blob_type(&self, blob: &BlobHash, mime: &str) -> Result<(), NodeError> {
        Ok(self.database().set_blob_type(blob, mime)?)
    }
}

/// A valid log has no gaps, so the log of an operation that just became
/// valid ends with it.
fn new_operations(became_valid: &StoredOp) -> NewOperations {
    let length = became_valid.seq + 1;
    let log = TopicLog::of_author(&became_valid.op.author, length);
    NewOperations {
        topic_id: became_valid.topic.to_string(),
        log_id: log.log_id,
        author: became_valid.op.author.clone(),
        length,
    }
}

fn logged(ops: Vec<(u64, Op)>) -> Vec<LoggedOp> {
    ops.into_iter()
        .map(|(seq, op)| LoggedOp::at(seq, op))
        .collect()
}

fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_micros() as u64)
        .unwrap_or_default()
}

mod processing;
mod streams;

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;
use tokio::sync::watch;
use tool::{
    BlobHash, BundleHash, Genesis, Tool, TopicId, UnknownOpType, VERSIONS_TOPIC_TYPE,
    api::{Log, LoggedOp, TopicLog, log_author},
};

use crate::{
    Database, NodeError, Op, Rejection, Topic, processors,
    versions::{
        self, CHANGE_REQUEST_OP_TYPE, ChangeRequest, DECLINE_OP_TYPE, Decline, VERSION_OP_TYPE,
        Version,
    },
};

/// One tool's data on this device: its topics and operations, judged by its
/// rules.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct ToolStore {
    tool: Arc<Tool>,
    database: Arc<Mutex<Database>>,
    /// Counts writes, so readers know when to look again.
    writes: Arc<watch::Sender<u64>>,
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
            writes: Arc::new(watch::channel(0).0),
        };
        store.database().insert_topic(&store.versions_topic())?;
        // The app may have stopped with operations half processed, or come
        // back with a newer bundle, whose rules some were waiting for.
        store.run_processors(&store.database())?;
        Ok(store)
    }

    fn genesis(&self) -> &Genesis {
        self.tool
            .genesis()
            .expect("a store is only made for a tool that is someone's")
    }

    /// The topic where the tool's author publishes its versions.
    pub fn versions_topic(&self) -> Topic {
        Topic {
            id: self.tool.versions_topic_id(),
            topic_type: VERSIONS_TOPIC_TYPE.to_string(),
            key: String::new(),
        }
    }

    /// Every version the author published that this device has, oldest first.
    pub fn versions(&self) -> Result<Vec<Version>, NodeError> {
        Ok(versions::read(
            &self.database(),
            &self.tool,
            self.genesis(),
        )?)
    }

    /// Whether this device can write: the author has published a version
    /// with the rules of the bundle it runs, which is what it writes under.
    /// Not until the author's versions arrive, and never if the author
    /// didn't publish these rules.
    pub fn can_write(&self) -> Result<bool, NodeError> {
        self.can_write_in(&self.database())
    }

    fn can_write_in(&self, database: &Database) -> Result<bool, NodeError> {
        let versions = versions::read(database, &self.tool, self.genesis())?;
        Ok(versions
            .iter()
            .any(|version| version.rules == self.tool.rules_hash()))
    }

    fn database(&self) -> MutexGuard<'_, Database> {
        self.database
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn announce_write(&self) {
        self.writes.send_modify(|count| *count += 1);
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
        let causal_past = processors::CausalPast {
            database: &database,
            deps: &draft.deps,
        };
        self.tool
            .validate(&topic_type, &draft, &causal_past)
            .map_err(Rejection::from)?;
        Ok(deps)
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

    /// Every change request, each as the author answered it, oldest first.
    pub fn change_requests(&self) -> Result<Vec<ChangeRequest>, NodeError> {
        Ok(versions::change_requests(
            &self.database(),
            &self.tool,
            self.genesis(),
        )?)
    }

    /// Checks a version `author` is about to publish, before it is signed,
    /// and returns what it builds on: everything in the versions topic so
    /// far, the change request it accepts among it.
    pub fn prepare_version(
        &self,
        author: &str,
        version: &Version,
    ) -> Result<Vec<String>, NodeError> {
        let payload = serde_json::to_value(version).map_err(crate::DatabaseError::from)?;
        self.prepare_in_versions(
            author,
            VERSION_OP_TYPE,
            payload,
            Some(version.bundle),
            version.accepts.as_deref(),
        )
    }

    /// Checks a change request `author` is about to publish, before it is
    /// signed, and returns what it builds on: everything in the versions
    /// topic so far, the version it was made on among it.
    pub fn prepare_change_request(
        &self,
        author: &str,
        request: &ChangeRequest,
    ) -> Result<Vec<String>, NodeError> {
        let payload = serde_json::to_value(request).map_err(crate::DatabaseError::from)?;
        self.prepare_in_versions(
            author,
            CHANGE_REQUEST_OP_TYPE,
            payload,
            Some(request.bundle),
            Some(&request.based_on),
        )
    }

    /// Checks a decline `author` is about to publish, before it is signed,
    /// and returns what it builds on: everything in the versions topic so
    /// far, the request it declines among it.
    pub fn prepare_decline(
        &self,
        author: &str,
        decline: &Decline,
    ) -> Result<Vec<String>, NodeError> {
        let payload = serde_json::to_value(decline).map_err(crate::DatabaseError::from)?;
        self.prepare_in_versions(
            author,
            DECLINE_OP_TYPE,
            payload,
            None,
            Some(&decline.declines),
        )
    }

    fn prepare_in_versions(
        &self,
        author: &str,
        op_type: &str,
        payload: Value,
        bundle: Option<BundleHash>,
        refers_to: Option<&str>,
    ) -> Result<Vec<String>, NodeError> {
        let database = self.database();
        let mut deps = database.heads(&self.tool.versions_topic_id())?;
        if let Some(referred) = refers_to
            && !deps.iter().any(|dep| dep == referred)
        {
            deps.push(referred.to_string());
        }
        let draft = Op {
            hash: String::new(),
            author: author.to_string(),
            timestamp: now_micros(),
            op_type: op_type.to_string(),
            payload,
            deps: deps.clone(),
            blobs: bundle
                .map(|bundle| BlobHash::from(*bundle.as_bytes()))
                .into_iter()
                .collect(),
            rules: String::new(),
        };
        versions::check(&database, &self.tool, self.genesis(), &draft)?.map_err(Rejection::from)?;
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

    /// How long each log of the tool's own topics is now.
    fn log_lengths(&self) -> Result<Vec<(TopicId, String, u64)>, NodeError> {
        let versions = self.tool.versions_topic_id();
        let mut lengths = self.database().log_lengths()?;
        lengths.retain(|(topic, _, _)| *topic != versions);
        Ok(lengths)
    }

    /// The tool's own topics this device is subscribed to, as they are now:
    /// those of a type today's rules have. One of a type they dropped can't
    /// be opened any more, so it is not one of the tool's.
    pub fn topics(&self) -> Result<Vec<Topic>, NodeError> {
        let mut topics = self.database().topics()?;
        topics.retain(|topic| self.tool.topic_types.contains_key(&topic.topic_type));
        Ok(topics)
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

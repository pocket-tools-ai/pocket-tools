pub(crate) mod queries;
mod validation;

use std::{
    sync::{Arc, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;
use tokio::sync::broadcast;
use tool::{
    Author, BlobHash, Genesis, LogId, Op, OpHash, Tool, TopicId, UnknownOpType,
    api::{Log, LoggedOp, NewOperations, TopicLog},
};

use super::{Database, Rejection, StoreError, Topic, database::SharedDatabase, versions};
use queries::StoredOp;

/// Past these, whoever listens too slowly misses some: it then reads every
/// log's length again.
const NEW_OPERATIONS_KEPT: usize = 1024;

/// An operation of one of the tool's own topics as it arrives, signed: what
/// the store keeps of it. Beside what the tool sees of it, where it sits in
/// its author's log and what it builds on, which is the order it is
/// validated in.
#[derive(Clone, Debug, PartialEq)]
pub struct ReceivedOp {
    /// Its position in its author's log, from 0.
    pub seq: u64,
    /// The topic's heads its author had seen.
    pub deps: Vec<OpHash>,
    pub op: Op,
}

/// The tool's own topics on this device and their operations, validated by
/// the tool's rules. Whatever becomes valid is announced.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct OperationsStore {
    tool: Arc<Tool>,
    database: SharedDatabase,
    new_operations: broadcast::Sender<NewOperations>,
}

impl OperationsStore {
    pub(crate) fn new(tool: Arc<Tool>, database: SharedDatabase) -> Result<Self, StoreError> {
        let store = OperationsStore {
            tool,
            database,
            new_operations: broadcast::channel(NEW_OPERATIONS_KEPT).0,
        };
        // The app may have stopped with operations half validated, or come
        // back with a newer bundle, whose rules some were waiting for.
        // Nobody listens yet: what becomes valid here is read like the rest.
        store.validate_pending(&store.database().connection)?;
        Ok(store)
    }

    fn genesis(&self) -> &Genesis {
        self.tool
            .genesis()
            .expect("a store is only made for a tool that is someone's")
    }

    fn database(&self) -> MutexGuard<'_, Database> {
        self.database.lock()
    }

    /// The topic of this type with this key, the same one on every device
    /// that has the tool, which this device then subscribes to.
    pub fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, StoreError> {
        if self.is_private(topic_type)? {
            return Err(StoreError::PrivateTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic {
            id: self.tool.topic_id(topic_type, key)?,
            topic_type: topic_type.to_string(),
            key: key.to_string(),
        })
    }

    /// The private topic of this type that p2panda knows as `topic_id`,
    /// which this device then subscribes to.
    pub fn space(&self, topic_type: &str, topic_id: TopicId) -> Result<Topic, StoreError> {
        if !self.is_private(topic_type)? {
            return Err(StoreError::PublicTopicType(topic_type.to_string()));
        }
        self.subscribe(Topic {
            id: topic_id,
            topic_type: topic_type.to_string(),
            key: String::new(),
        })
    }

    /// Whether topics of this type are private, by today's rules: a type
    /// they don't have is unknown, whatever earlier rules said.
    pub fn is_private(&self, topic_type: &str) -> Result<bool, StoreError> {
        self.tool
            .is_private(topic_type)
            .ok_or_else(|| UnknownOpType::TopicType(topic_type.to_string()).into())
    }

    fn subscribe(&self, topic: Topic) -> Result<Topic, StoreError> {
        queries::insert_topic(&self.database().connection, &topic)?;
        Ok(topic)
    }

    /// The type of a topic this device is subscribed to.
    pub fn topic_type(&self, topic: &TopicId) -> Result<Option<String>, StoreError> {
        Ok(queries::topic_type(&self.database().connection, topic)?)
    }

    /// The tool's own topics this device is subscribed to, as they are now:
    /// those of a type today's rules have. One of a type they dropped can't
    /// be opened any more, so it is not one of the tool's.
    pub fn topics(&self) -> Result<Vec<Topic>, StoreError> {
        let mut topics = queries::topics(&self.database().connection)?;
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
        author: &Author,
        op_type: &str,
        payload: &Value,
        blobs: &[BlobHash],
    ) -> Result<Vec<OpHash>, StoreError> {
        let database = self.database();
        let topic_type = queries::topic_type(&database.connection, topic)?
            .ok_or_else(|| StoreError::UnknownTopic(topic.to_string()))?;
        if !versions::store::can_write(&database.connection, &self.tool)? {
            return Err(StoreError::NoVersion);
        }
        let deps = queries::heads(&database.connection, topic)?;
        let draft = Op {
            hash: OpHash::NOT_SIGNED_YET,
            author: *author,
            timestamp: now_micros(),
            op_type: op_type.to_string(),
            payload: payload.clone(),
            blobs: blobs.to_vec(),
            rules: self.tool.rules_hash(),
        };
        let causal_past = validation::CausalPast {
            connection: &database.connection,
            deps: &deps,
        };
        self.tool
            .validate(&topic_type, &draft, &causal_past)
            .map_err(Rejection::from)?;
        Ok(deps)
    }

    /// Where the author's next operation goes in their log of the topic.
    pub(crate) fn next_seq(&self, topic: &TopicId, author: &Author) -> Result<u64, StoreError> {
        let next: u64 = self.database().connection.query_row(
            "SELECT COALESCE(MAX(seq) + 1, 0) FROM operations WHERE topic = ?1 AND author = ?2",
            [topic.to_string(), author.to_string()],
            |row| row.get(0),
        )?;
        Ok(next)
    }

    /// Takes in an operation of one of the tool's own topics, whoever
    /// published it and in whatever order it arrives, and validates
    /// everything that was waiting for it. What becomes valid is announced.
    /// An operation this device already has changes nothing.
    pub(crate) fn receive(&self, topic: &TopicId, received: &ReceivedOp) -> Result<(), StoreError> {
        let became_valid = {
            let database = self.database();
            // A topic is only subscribed to after working its id out from its
            // type and key, so an operation can't make a topic count as
            // another type.
            if queries::topic_type(&database.connection, topic)?.is_none() {
                return Err(StoreError::UnknownTopic(topic.to_string()));
            }
            queries::insert_received(&database.connection, topic, received)?;
            self.validate_pending(&database.connection)?
        };
        self.announce(became_valid);
        Ok(())
    }

    /// Validates what was waiting for a version of the tool that has just
    /// arrived: the one with the rules it names.
    pub(crate) fn validate_waiting(&self) -> Result<(), StoreError> {
        let became_valid = self.validate_pending(&self.database().connection)?;
        self.announce(became_valid);
        Ok(())
    }

    fn announce(&self, became_valid: Vec<StoredOp>) {
        // A log that got several is told once, with the length it has now.
        let mut grown: Vec<NewOperations> = Vec::new();
        for stored in became_valid {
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
            // Nobody may be listening.
            let _ = self.new_operations.send(log);
        }
    }

    /// Each log of the tool's own topics that gets new valid operations from
    /// now on, with its length then. What is there already is read with
    /// `all_logs_for_topic`.
    pub fn new_operations(&self) -> broadcast::Receiver<NewOperations> {
        self.new_operations.subscribe()
    }

    /// Everyone with a valid operation in the topic.
    pub fn authors(&self, topic: &TopicId) -> Result<Vec<Author>, StoreError> {
        Ok(queries::authors(&self.database().connection, topic)?)
    }

    /// Everyone with a valid operation in any of the tool's own topics.
    pub(crate) fn authors_of_every_topic(&self) -> Result<Vec<Author>, StoreError> {
        Ok(queries::authors_of_every_topic(
            &self.database().connection,
        )?)
    }

    /// Every author's log in the topic, as they are now.
    pub fn logs(&self, topic: &TopicId) -> Result<Vec<Log>, StoreError> {
        let database = self.database();
        let mut logs = Vec::new();
        for author in queries::authors(&database.connection, topic)? {
            let ops = queries::log_from(&database.connection, topic, &author, 0)?;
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
    pub fn all_logs_for_topic(&self, topic: &TopicId) -> Result<Vec<TopicLog>, StoreError> {
        let lengths = queries::log_lengths(&self.database().connection)?;
        Ok(lengths
            .into_iter()
            .filter(|(of_topic, _, _)| of_topic == topic)
            .map(|(_, author, length)| TopicLog::of_author(author, length))
            .collect())
    }

    /// The log's operations at positions `start` up to, not including, `end`.
    pub fn get_log(
        &self,
        topic: &TopicId,
        log_id: &LogId,
        start: u64,
        end: u64,
    ) -> Result<Vec<LoggedOp>, StoreError> {
        let ops = queries::log_range(
            &self.database().connection,
            topic,
            &log_id.author(),
            start,
            end,
        )?;
        Ok(logged(ops))
    }

    /// The log's operations whose timestamp is `start` or later and before
    /// `end`, in the log's order. Without a bound, that side is open.
    pub fn get_log_by_timestamp(
        &self,
        topic: &TopicId,
        log_id: &LogId,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, StoreError> {
        let ops = queries::log_between_timestamps(
            &self.database().connection,
            topic,
            &log_id.author(),
            start,
            end,
        )?;
        Ok(logged(ops))
    }

    /// What the operation builds on: the topic's heads its author had seen.
    /// Nothing for one this device does not have.
    pub fn builds_on(&self, op: &OpHash) -> Result<Vec<OpHash>, StoreError> {
        let stored = queries::op(&self.database().connection, op)?;
        Ok(stored.map_or_else(Vec::new, |stored| stored.received.deps))
    }

    /// The topic of an operation that names the blob, if one does.
    pub fn topic_naming_blob(&self, blob: &BlobHash) -> Result<Option<TopicId>, StoreError> {
        Ok(queries::topic_naming_blob(
            &self.database().connection,
            blob,
        )?)
    }

    /// Each blob an operation the rules have not refused names: one that
    /// still waits to be validated names its blobs too.
    pub fn blobs_named(&self) -> Result<Vec<NamedBlob>, StoreError> {
        let named = queries::blobs_named(&self.database().connection)?;
        Ok(named
            .into_iter()
            .map(|(topic, author, blob)| NamedBlob {
                blob,
                topic,
                author,
            })
            .collect())
    }
}

/// A blob, and where an operation names it.
pub struct NamedBlob {
    pub blob: BlobHash,
    pub topic: TopicId,
    pub author: Author,
}

/// A valid log has no gaps, so the log of an operation that just became
/// valid ends with it.
fn new_operations(became_valid: &StoredOp) -> NewOperations {
    let author = became_valid.received.op.author;
    NewOperations {
        topic_id: became_valid.topic,
        log_id: LogId::of_author(author),
        author,
        length: became_valid.received.seq + 1,
    }
}

fn logged(ops: Vec<(u64, Op)>) -> Vec<LoggedOp> {
    ops.into_iter()
        .map(|(seq, op)| LoggedOp::at(seq, op))
        .collect()
}

pub(crate) fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_micros() as u64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;
    use tool::ToolBundle;

    use super::*;
    use crate::versions::VersionsStore;

    use crate::ReceivedVersionOp;

    fn author() -> Author {
        Author::stand_in("the tool's author")
    }

    fn list_tool() -> Arc<Tool> {
        let files = [
            (
                "manifest.json",
                r#"{ "name": "Compra", "icon": "icon.svg" }"#,
            ),
            ("icon.svg", "<svg/>"),
            ("topics/items/topic.json", r#"{ "private": false }"#),
            (
                "topics/items/ops/add-item/schema.json",
                r#"{ "type": "object", "required": ["text"] }"#,
            ),
            (
                "topics/items/ops/add-item/validate.js",
                "export function validate(op) { return op.payload.text.trim().length > 0; }",
            ),
        ];
        let files: BTreeMap<String, Vec<u8>> = files
            .into_iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect();
        let bundle = ToolBundle::new(files).unwrap();
        let nonce = tool::GenesisNonce::from([0; 16]);
        Arc::new(bundle.made_by(author(), nonce).compile().unwrap())
    }

    fn first_version(tool: &Tool) -> ReceivedVersionOp {
        ReceivedVersionOp {
            hash: OpHash::of(b"version-1"),
            author: author(),
            seq: 0,
            timestamp: 0,
            op: versions::VersionOp::Version {
                bundle: tool.bundle().hash(),
                rules: tool.rules_hash(),
                accepts: None,
            },
        }
    }

    /// What Joan published at `seq`, with the hash of `j{seq}`.
    fn from_peer(tool: &Tool, seq: u64, text: &str, deps: &[&str]) -> ReceivedOp {
        ReceivedOp {
            seq,
            deps: deps.iter().map(|dep| OpHash::of(dep.as_bytes())).collect(),
            op: Op {
                hash: OpHash::of(format!("j{seq}").as_bytes()),
                author: Author::stand_in("joan"),
                timestamp: seq,
                op_type: "add-item".to_string(),
                payload: json!({ "text": text }),
                blobs: Vec::new(),
                rules: tool.rules_hash(),
            },
        }
    }

    #[test]
    fn everyone_who_wrote_in_the_tool_is_one_of_its_authors() {
        let tool = list_tool();
        let database = Database::open_in_memory().unwrap();
        let store = crate::ToolStore::new(tool.clone(), database).unwrap();
        assert_eq!(store.every_author().unwrap(), vec![author()]);

        store.receive_version(&first_version(&tool)).unwrap();
        let change_request = ReceivedVersionOp {
            hash: OpHash::of(b"request-1"),
            author: Author::stand_in("pau"),
            seq: 0,
            timestamp: 1,
            op: versions::VersionOp::ChangeRequest {
                bundle: tool.bundle().hash(),
                rules: tool.rules_hash(),
                based_on: OpHash::of(b"version-1"),
            },
        };
        store.receive_version(&change_request).unwrap();
        let items = store.operations.topic("items", "").unwrap();
        let from_joan = from_peer(&tool, 0, "pomes", &[]);
        store.receive(&items.id, &from_joan).unwrap();
        let by = |name: &str, hash: &[u8], text: &str| {
            let mut received = from_peer(&tool, 0, text, &[]);
            received.op.hash = OpHash::of(hash);
            received.op.author = Author::stand_in(name);
            received
        };
        let refused_by_the_rules = by("nobody", b"n0", " ");
        store.receive(&items.id, &refused_by_the_rules).unwrap();
        // The tool's author writes in its own topics too, and is there once.
        let mut from_the_author = by("", b"a0", "pa");
        from_the_author.op.author = author();
        store.receive(&items.id, &from_the_author).unwrap();

        assert_eq!(
            store.every_author().unwrap(),
            vec![author(), Author::stand_in("pau"), Author::stand_in("joan")]
        );
    }

    // Here and not with the other tests: through `receive` nothing is left
    // unvalidated, so only the queries can leave what a stopped app leaves.
    #[test]
    fn work_left_unfinished_is_finished_on_opening() {
        let tool = list_tool();
        let database = SharedDatabase::new(Database::open_in_memory().unwrap());
        let versions = VersionsStore::new(tool.clone(), database.clone()).unwrap();
        versions.receive(&first_version(&tool)).unwrap();
        let topic = Topic {
            id: tool.topic_id("items", "").unwrap(),
            topic_type: "items".to_string(),
            key: String::new(),
        };
        {
            let database = database.lock();
            let connection = &database.connection;
            queries::insert_topic(connection, &topic).unwrap();
            let first = from_peer(&tool, 0, "pomes", &[]);
            queries::insert_received(connection, &topic.id, &first).unwrap();
            let second = from_peer(&tool, 1, "pa", &["j0"]);
            queries::insert_received(connection, &topic.id, &second).unwrap();
        }

        let reopened = OperationsStore::new(tool, database).unwrap();
        let texts: Vec<_> = reopened
            .logs(&topic.id)
            .unwrap()
            .into_iter()
            .flat_map(|log| log.ops)
            .map(|op| op.payload["text"].clone())
            .collect();
        assert_eq!(texts, vec![json!("pomes"), json!("pa")]);
    }
}

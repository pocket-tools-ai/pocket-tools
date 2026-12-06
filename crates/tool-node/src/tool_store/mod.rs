mod processing;
mod streams;

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;
use tokio::sync::watch;
use tool::ToolFiles;

use sandbox::Sandbox;
use schema::SchemaValidator;

use crate::{Database, NodeError, Op, Rejection, Topic, processors};

/// One tool's data on this device: its topics and operations, judged by its
/// rules.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct ToolStore {
    network: String,
    tool: Arc<ToolFiles>,
    database: Arc<Mutex<Database>>,
    schema_validator: Arc<dyn SchemaValidator + Send + Sync>,
    sandbox: Arc<dyn Sandbox + Send + Sync>,
    /// Counts writes, so readers know when to look again.
    writes: Arc<watch::Sender<u64>>,
}

impl ToolStore {
    /// `schema_validator` and `sandbox` run the tool's rules; one of each can serve
    /// every tool, which keeps their caches warm.
    pub fn new(
        tool: Arc<ToolFiles>,
        database: Database,
        schema_validator: Arc<dyn SchemaValidator + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
    ) -> Self {
        ToolStore {
            network: tool.network_id().to_hex().to_string(),
            tool,
            database: Arc::new(Mutex::new(database)),
            schema_validator,
            sandbox,
            writes: Arc::new(watch::channel(0).0),
        }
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
    /// that has the tool, which this device then follows.
    pub fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, NodeError> {
        if self.is_private(topic_type) {
            return Err(NodeError::PrivateTopicType(topic_type.to_string()));
        }
        self.follow(Topic {
            topic_ref: self.tool.topic_ref(topic_type, key)?,
            topic_type: topic_type.to_string(),
            key: key.to_string(),
        })
    }

    /// The private topic of this type that p2panda knows as `space_ref`,
    /// which this device then follows.
    pub fn space(&self, topic_type: &str, space_ref: &str) -> Result<Topic, NodeError> {
        if !self.is_private(topic_type) {
            return Err(NodeError::PublicTopicType(topic_type.to_string()));
        }
        if blake3::Hash::from_hex(space_ref).is_err() {
            return Err(NodeError::UnknownTopic(space_ref.to_string()));
        }
        self.follow(Topic {
            topic_ref: space_ref.to_string(),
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

    fn follow(&self, topic: Topic) -> Result<Topic, NodeError> {
        let database = self.database();
        let already_followed = database
            .topic_type(&self.network, &topic.topic_ref)?
            .is_some();
        database.insert_topic(&self.network, &topic)?;
        drop(database);
        if !already_followed {
            self.announce_write();
        }
        Ok(topic)
    }

    /// Checks what `author` is about to publish against the tool's rules,
    /// before it is signed, and returns the operations it should depend on:
    /// `refs` plus the topic's current heads.
    pub fn prepare(
        &self,
        topic: &str,
        author: &str,
        op_type: &str,
        payload: &Value,
        refs: Vec<String>,
    ) -> Result<Vec<String>, NodeError> {
        let database = self.database();
        let topic_type = database
            .topic_type(&self.network, topic)?
            .ok_or_else(|| NodeError::UnknownTopic(topic.to_string()))?;
        let mut deps = refs;
        for head in database.heads(&self.network, topic)? {
            if !deps.contains(&head) {
                deps.push(head);
            }
        }
        processors::schema::check(
            &self.tool,
            self.schema_validator.as_ref(),
            &topic_type,
            op_type,
            payload,
        )
        .map_err(Rejection::from)?;
        let draft = Op {
            hash: String::new(),
            author: author.to_string(),
            timestamp: now_micros(),
            op_type: op_type.to_string(),
            payload: payload.clone(),
            deps: deps.clone(),
        };
        let causal_past = processors::CausalPast {
            database: &database,
            network: &self.network,
            deps: &draft.deps,
        };
        processors::validation::check(
            &self.tool,
            self.sandbox.as_ref(),
            &topic_type,
            &draft,
            &causal_past,
        )
        .map_err(Rejection::from)?;
        Ok(deps)
    }

    pub fn tool(&self) -> &ToolFiles {
        &self.tool
    }

    pub fn network_id(&self) -> &str {
        &self.network
    }

    /// The topics this device follows in this tool, as they are now.
    pub fn followed_topics(&self) -> Result<Vec<Topic>, NodeError> {
        Ok(self.database().topics(&self.network)?)
    }

    /// Takes in an operation another author published, in whatever order it
    /// arrives. It shows up in the streams once the processors accept it.
    pub fn receive(&self, topic: &str, seq: u64, op: &Op) -> Result<(), NodeError> {
        let database = self.database();
        // A topic is only followed after working its id out from its type and
        // key, so an operation can't make a topic count as another type.
        if database.topic_type(&self.network, topic)?.is_none() {
            return Err(NodeError::UnknownTopic(topic.to_string()));
        }
        database.insert_received(&self.network, topic, seq, op)?;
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

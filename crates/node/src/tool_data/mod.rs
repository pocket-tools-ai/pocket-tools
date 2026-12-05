mod processing;
mod streams;

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;
use tokio::sync::watch;
use tool::{Tool, UnknownOpType};

use sandbox::Sandbox;
use schema::SchemaValidator;

use crate::{NodeError, Op, Rejection, Store, Topic, processors};

/// One tool's data on this device: its topics and operations, judged by its
/// rules.
/// Cheap to clone: every clone is the same data.
#[derive(Clone)]
pub struct ToolData {
    network: String,
    tool: Arc<Tool>,
    store: Arc<Mutex<Store>>,
    schema_validator: Arc<dyn SchemaValidator + Send + Sync>,
    sandbox: Arc<dyn Sandbox + Send + Sync>,
    /// Counts writes, so readers know when to look at the store again.
    writes: Arc<watch::Sender<u64>>,
}

impl ToolData {
    /// `schema_validator` and `sandbox` run the tool's rules; one of each can serve
    /// every tool, which keeps their caches warm.
    pub fn new(
        tool: Arc<Tool>,
        store: Store,
        schema_validator: Arc<dyn SchemaValidator + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
    ) -> Self {
        ToolData {
            network: tool.network_id().to_hex().to_string(),
            tool,
            store: Arc::new(Mutex::new(store)),
            schema_validator,
            sandbox,
            writes: Arc::new(watch::channel(0).0),
        }
    }

    fn store(&self) -> MutexGuard<'_, Store> {
        self.store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn announce_write(&self) {
        self.writes.send_modify(|count| *count += 1);
    }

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
        let store = self.store();
        let already_followed = store.topic_type(&self.network, &topic.topic_ref)?.is_some();
        store.insert_topic(&self.network, &topic)?;
        drop(store);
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
        let store = self.store();
        let topic_type = store
            .topic_type(&self.network, topic)?
            .ok_or_else(|| NodeError::UnknownTopic(topic.to_string()))?;
        let mut deps = refs;
        for head in store.heads(&self.network, topic)? {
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
            store: &store,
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

    pub fn network_id(&self) -> &str {
        &self.network
    }

    /// The topics this device follows in this tool, as they are now.
    pub fn followed_topics(&self) -> Result<Vec<Topic>, NodeError> {
        Ok(self.store().topics(&self.network)?)
    }

    /// Takes in an operation another author published, in whatever order it
    /// arrives. It shows up in the streams once the processors accept it.
    pub fn receive(&self, topic: &str, seq: u64, op: &Op) -> Result<(), NodeError> {
        let store = self.store();
        // A topic is only followed after working its id out from its type and
        // key, so an operation can't make a topic count as another type.
        if store.topic_type(&self.network, topic)?.is_none() {
            return Err(NodeError::UnknownTopic(topic.to_string()));
        }
        store.insert_received(&self.network, topic, seq, op)?;
        self.run_processors(&store)?;
        drop(store);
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

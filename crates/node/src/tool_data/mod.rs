mod processing;
mod streams;

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};
use tool::{Tool, UnknownOpType};

use crate::{NodeError, Op, Rejection, Status, Topic, node::Shared, processors};

/// One tool's data on this device: its topics and operations, judged by its
/// rules.
#[derive(Clone)]
pub struct ToolData {
    network: String,
    tool: Arc<Tool>,
    shared: Arc<Shared>,
}

impl ToolData {
    pub(crate) fn new(tool: Arc<Tool>, shared: Arc<Shared>) -> Self {
        ToolData {
            network: tool.network_id().to_hex().to_string(),
            tool,
            shared,
        }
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
        let store = self.shared.store();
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
            self.shared.schema.as_ref(),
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
            self.shared.sandbox.as_ref(),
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
        Ok(self.shared.store().topics(&self.network)?)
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

    pub fn delete(&self) -> Result<(), NodeError> {
        self.shared.store().delete_network(&self.network)?;
        self.shared.announce_write();
        Ok(())
    }
}

fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_micros() as u64)
        .unwrap_or_default()
}

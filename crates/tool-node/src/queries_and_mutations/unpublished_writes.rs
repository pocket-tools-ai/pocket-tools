use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};
use tool::{Author, BlobHash, OpHash, TopicId, api::StoreCall};
use tool_store::{ToolStore, Topic};

use crate::{ToolNode, ToolNodeError};

/// As for a function: what one call writes, a person should still be able to
/// wait for.
const MAX_OPERATIONS: usize = 100;

/// What a mutation has written so far, in a copy of the tool's data that only
/// it sees.
pub(super) struct UnpublishedWrites {
    copy: ToolStore,
    me: Author,
    operations: Mutex<Vec<UnpublishedOperation>>,
}

struct UnpublishedOperation {
    /// Until it is signed.
    stand_in_hash: OpHash,
    topic_id: TopicId,
    op_type: String,
    payload: Value,
    blobs: Vec<BlobHash>,
}

impl UnpublishedWrites {
    pub(super) fn on_a_copy_of(node: &ToolNode) -> Result<Self, ToolNodeError> {
        Ok(UnpublishedWrites {
            copy: ToolStore::new(node.store.tool().clone(), node.store_copy()?)?,
            me: node.author(),
            operations: Mutex::default(),
        })
    }

    fn operations(&self) -> MutexGuard<'_, Vec<UnpublishedOperation>> {
        self.operations
            .lock()
            .expect("nothing panics while holding it")
    }

    pub(super) fn answer_store_call(&self, call: StoreCall) -> Result<Value, ToolNodeError> {
        Ok(self.copy.answer_store_call(call)?)
    }

    pub(super) fn create_operation(
        &self,
        topic_id: TopicId,
        op_type: String,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<Value, ToolNodeError> {
        let mut operations = self.operations();
        if operations.len() == MAX_OPERATIONS {
            return Err(ToolNodeError::TooManyOperations(MAX_OPERATIONS));
        }
        let written = self.copy.write_unsigned(
            &topic_id,
            &self.me,
            &op_type,
            payload.clone(),
            blobs.clone(),
        )?;
        operations.push(UnpublishedOperation {
            stand_in_hash: written.op.hash,
            topic_id,
            op_type,
            payload,
            blobs,
        });
        Ok(json!(written))
    }

    pub(super) fn follow_topics_of(&self, node: &ToolNode) -> Result<(), ToolNodeError> {
        let topics = &self.copy.topics;
        let known = topics.subscribed()?;
        for topic in node.store.topics.subscribed()? {
            if known.contains(&topic) {
                continue;
            }
            match &topic {
                Topic::Public {
                    topic_type, key, ..
                } => topics.subscribe_to_public_topic(topic_type, key)?,
                Topic::Private { id, topic_type } => {
                    topics.subscribe_to_private_topic(topic_type, *id)?
                }
            };
        }
        Ok(())
    }

    /// Gives back `output` with the hashes the operations got.
    // TODO: publish all in one transaction once p2panda takes one from outside:
    // each of these is its own, so a phone that stops halfway leaves the first.
    pub(super) async fn publish(
        self,
        node: &ToolNode,
        output: Value,
    ) -> Result<Value, ToolNodeError> {
        let operations = self
            .operations
            .into_inner()
            .expect("nothing panics while holding it");
        let total = operations.len();
        let mut signed = SignedHashes::default();
        for (published, operation) in operations.into_iter().enumerate() {
            let payload = signed.put_in(operation.payload);
            let publishing = async {
                let topic = node.get_open_topic(&operation.topic_id)?;
                topic
                    .publish(&operation.op_type, payload, operation.blobs)
                    .await
            };
            match publishing.await {
                Ok(hash) => signed.0.push((operation.stand_in_hash, hash)),
                Err(why) if published == 0 => return Err(why),
                Err(why) => {
                    return Err(ToolNodeError::PartlyPublished {
                        published,
                        total,
                        why: Box::new(why),
                    });
                }
            }
        }
        Ok(signed.put_in(output))
    }
}

/// Each with the stand-in it had before.
#[derive(Default)]
struct SignedHashes(Vec<(OpHash, OpHash)>);

impl SignedHashes {
    fn put_in(&self, value: Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.put_in_text(text)),
            Value::Array(items) => items.into_iter().map(|item| self.put_in(item)).collect(),
            Value::Object(fields) => fields
                .into_iter()
                .map(|(name, value)| (self.put_in_text(name), self.put_in(value)))
                .collect(),
            other => other,
        }
    }

    /// Also as a part of it: a hash is long enough to be nothing else.
    fn put_in_text(&self, mut text: String) -> String {
        for (stand_in, signed) in &self.0 {
            let stand_in = stand_in.to_string();
            if text.contains(&stand_in) {
                text = text.replace(&stand_in, &signed.to_string());
            }
        }
        text
    }
}

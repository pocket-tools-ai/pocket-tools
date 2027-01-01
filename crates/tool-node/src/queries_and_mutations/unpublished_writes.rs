use std::sync::{
    Arc, Mutex, MutexGuard,
    atomic::{AtomicU64, Ordering},
};

use serde_json::{Value, json};
use tool::{Author, BlobHash, OpHash, TopicId, api::StoreCall};
use tool_store::{Database, ToolStore, Topic};

use crate::{ToolNode, ToolNodeError};

/// What a mutation has written so far in one tool, in a copy of its data that
/// only that mutation sees.
pub struct UnpublishedWrites {
    me: Author,
    order: CreationOrder,
    written: Mutex<Written>,
}

struct Written {
    copy: ToolStore,
    operations: Vec<UnpublishedOperation>,
}

struct UnpublishedOperation {
    /// Among those of every tool the mutation writes in.
    place: u64,
    /// Until it is signed.
    stand_in_hash: OpHash,
    topic_id: TopicId,
    op_type: String,
    payload: Value,
    blobs: Vec<BlobHash>,
}

/// One for all the tools a mutation writes in: an operation of one may name
/// another's.
#[derive(Clone, Default)]
pub struct CreationOrder(Arc<AtomicU64>);

/// What to go back to if something the mutation calls fails.
pub struct Checkpoint {
    copy: Database,
    operations_count: usize,
}

impl UnpublishedWrites {
    pub fn on_a_copy_of(node: &ToolNode, order: CreationOrder) -> Result<Self, ToolNodeError> {
        let copy = ToolStore::new(node.store.tool().clone(), node.store_copy()?)?;
        Ok(UnpublishedWrites {
            me: node.author(),
            order,
            written: Mutex::new(Written {
                copy,
                operations: Vec::new(),
            }),
        })
    }

    fn written(&self) -> MutexGuard<'_, Written> {
        self.written
            .lock()
            .expect("nothing panics while holding it")
    }

    pub fn checkpoint(&self) -> Result<Checkpoint, ToolNodeError> {
        let written = self.written();
        Ok(Checkpoint {
            copy: written.copy.copy_in_memory()?,
            operations_count: written.operations.len(),
        })
    }

    pub fn go_back_to(&self, checkpoint: Checkpoint) -> Result<(), ToolNodeError> {
        let mut written = self.written();
        written.copy = ToolStore::new(written.copy.tool().clone(), checkpoint.copy)?;
        written.operations.truncate(checkpoint.operations_count);
        Ok(())
    }

    pub(super) fn answer_store_call(&self, call: StoreCall) -> Result<Value, ToolNodeError> {
        Ok(self.written().copy.answer_store_call(call)?)
    }

    pub(super) fn create_operation(
        &self,
        topic_id: TopicId,
        op_type: String,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<Value, ToolNodeError> {
        let mut written = self.written();
        let logged = written.copy.write_unsigned(
            &topic_id,
            &self.me,
            &op_type,
            payload.clone(),
            blobs.clone(),
        )?;
        written.operations.push(UnpublishedOperation {
            place: self.order.0.fetch_add(1, Ordering::Relaxed),
            stand_in_hash: logged.op.hash,
            topic_id,
            op_type,
            payload,
            blobs,
        });
        Ok(json!(logged))
    }

    pub(super) fn follow_topics_of(&self, node: &ToolNode) -> Result<(), ToolNodeError> {
        let written = self.written();
        let topics = &written.copy.topics;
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
}

pub struct WritesOfNode<'a> {
    pub node: &'a ToolNode,
    pub writes: &'a UnpublishedWrites,
}

/// All that a mutation wrote, in the order it did. Gives back `output` with the
/// hashes the operations got.
// TODO: publish all in one transaction once p2panda takes one from outside: each
// of these is its own, so a phone that stops halfway leaves the first. SQLite
// commits the files of several tools at once with `ATTACH`, without WAL.
pub async fn publish_in_order(
    writes: &[WritesOfNode<'_>],
    output: Value,
) -> Result<Value, ToolNodeError> {
    let mut operations: Vec<(&ToolNode, UnpublishedOperation)> = Vec::new();
    for WritesOfNode { node, writes } in writes {
        let written = std::mem::take(&mut writes.written().operations);
        operations.extend(written.into_iter().map(|operation| (*node, operation)));
    }
    operations.sort_by_key(|(_, operation)| operation.place);
    let total = operations.len();
    let mut signed = SignedHashes::default();
    for (published, (node, operation)) in operations.into_iter().enumerate() {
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

/// Each with the stand-in it had before.
#[derive(Default)]
struct SignedHashes(Vec<(OpHash, OpHash)>);

impl SignedHashes {
    fn put_in(&self, value: Value) -> Value {
        if self.0.is_empty() {
            return value;
        }
        let mut json = value.to_string();
        for (stand_in, signed) in &self.0 {
            let stand_in = stand_in.to_string();
            if json.contains(&stand_in) {
                json = json.replace(&stand_in, &signed.to_string());
            }
        }
        serde_json::from_str(&json).expect("a hash in place of another leaves it JSON")
    }
}

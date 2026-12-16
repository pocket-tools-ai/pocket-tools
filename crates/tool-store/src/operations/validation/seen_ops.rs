use rusqlite::Connection;
use serde_json::{Value, json};
use tool::{CausalPast, OpHash, TopicContext, TopicId};

use super::queries::{self, StoredOp};

/// What a validate function may look at: the operations of the topic that
/// the author of the one being validated, or drafted, had `seen`.
pub struct SeenOps<'a> {
    pub connection: &'a Connection,
    pub topic: &'a TopicId,
    pub seen: &'a CausalPast,
}

impl SeenOps<'_> {
    fn seen_op(&self, hash: &OpHash) -> Option<StoredOp> {
        // Positions are counted in the logs of this topic: an operation at
        // one of them in another topic is not what the author had seen.
        queries::valid_op(self.connection, hash)
            .ok()?
            .filter(|stored| {
                stored.topic == *self.topic && self.seen.holds(&stored.op.author, stored.seq)
            })
    }
}

impl TopicContext for SeenOps<'_> {
    fn get(&self, hash: &OpHash) -> Option<Value> {
        self.seen_op(hash).map(|stored| json!(stored.op))
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Vec<Value> {
        let Some(newest) = self.seen_op(hash) else {
            return Vec::new();
        };
        let from_seq = (newest.seq + 1).saturating_sub(max_ops as u64);
        queries::log_range(
            self.connection,
            &newest.topic,
            &newest.op.author,
            from_seq,
            newest.seq + 1,
        )
        .unwrap_or_default()
        .into_iter()
        .map(|(_, op)| json!(op))
        .collect()
    }
}

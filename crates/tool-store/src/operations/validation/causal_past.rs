use std::collections::BTreeSet;

use rusqlite::Connection;
use serde_json::{Value, json};
use tool::{OpHash, TopicContext};

use super::queries::{self, StoredOp};

/// What a validate or notify function may look at: only operations reachable
/// from what the operation being validated builds on, so every peer that has
/// the operation can answer the same.
pub struct CausalPast<'a> {
    pub connection: &'a Connection,
    pub deps: &'a [OpHash],
}

impl CausalPast<'_> {
    fn reachable(&self, hash: &OpHash) -> Option<StoredOp> {
        // Only a valid operation is ever reached, so nothing is walked for
        // one that is not.
        let sought = queries::valid_op(self.connection, hash).ok()??;
        let mut to_visit: Vec<OpHash> = self.deps.to_vec();
        let mut visited = BTreeSet::new();
        while let Some(visiting) = to_visit.pop() {
            if !visited.insert(visiting) {
                continue;
            }
            if visiting == *hash {
                return Some(sought);
            }
            to_visit.extend(queries::deps_of_valid(self.connection, &visiting).ok()??);
        }
        None
    }
}

impl TopicContext for CausalPast<'_> {
    fn get(&self, hash: &OpHash) -> Option<Value> {
        self.reachable(hash).map(|stored| json!(stored.op))
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Vec<Value> {
        let Some(newest) = self.reachable(hash) else {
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

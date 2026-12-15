use std::collections::BTreeSet;

use rusqlite::Connection;
use serde_json::{Value, json};
use tool::TopicContext;

use super::queries::{self, StoredOp};

/// What a validate or notify function may look at: only operations reachable
/// from the dependencies of the operation being judged, so every peer that
/// has the operation can answer the same.
pub struct CausalPast<'a> {
    pub connection: &'a Connection,
    pub deps: &'a [String],
}

impl CausalPast<'_> {
    fn reachable(&self, hash: &str) -> Option<StoredOp> {
        let mut to_visit: Vec<String> = self.deps.to_vec();
        let mut visited = BTreeSet::new();
        while let Some(visiting) = to_visit.pop() {
            if !visited.insert(visiting.clone()) {
                continue;
            }
            let stored = queries::valid_op(self.connection, &visiting).ok()??;
            if visiting == hash {
                return Some(stored);
            }
            to_visit.extend(stored.op.deps);
        }
        None
    }
}

impl TopicContext for CausalPast<'_> {
    fn get(&self, hash: &str) -> Option<Value> {
        self.reachable(hash).map(|stored| json!(stored.op))
    }

    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value> {
        let Some(newest) = self.reachable(hash) else {
            return Vec::new();
        };
        let from_seq = (newest.seq + 1).saturating_sub(max_ops as u64);
        queries::log_from(self.connection, &newest.topic, &newest.op.author, from_seq)
            .unwrap_or_default()
            .into_iter()
            .filter(|(seq, _)| *seq <= newest.seq)
            .map(|(_, op)| json!(op))
            .collect()
    }
}

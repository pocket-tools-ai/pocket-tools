use std::collections::BTreeSet;

use serde_json::Value;
use tool::TopicContext;

use crate::{Database, StoredOp};

/// What a validate or notify function may look at: only operations reachable
/// from the dependencies of the operation being judged, so every peer that
/// has the operation can answer the same.
pub struct CausalPast<'a> {
    pub database: &'a Database,
    pub deps: &'a [String],
    pub topic_key: Option<String>,
}

impl CausalPast<'_> {
    fn reachable(&self, hash: &str) -> Option<StoredOp> {
        let mut to_visit: Vec<String> = self.deps.to_vec();
        let mut visited = BTreeSet::new();
        while let Some(visiting) = to_visit.pop() {
            if !visited.insert(visiting.clone()) {
                continue;
            }
            let stored = self.database.valid_op(&visiting).ok()??;
            // An operation carried over by a migration also answers to the hash
            // it had in the older network, so what refers to it there still
            // finds it.
            let was = stored.op.origin.as_ref().map(|origin| origin.hash.as_str());
            if visiting == hash || was == Some(hash) {
                return Some(stored);
            }
            to_visit.extend(stored.op.deps);
        }
        None
    }
}

impl TopicContext for CausalPast<'_> {
    fn get(&self, hash: &str) -> Option<Value> {
        self.reachable(hash).map(|stored| stored.op.for_rules())
    }

    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value> {
        let Some(newest) = self.reachable(hash) else {
            return Vec::new();
        };
        let from_seq = (newest.seq + 1).saturating_sub(max_ops as u64);
        self.database
            .log_from(&newest.topic, &newest.op.author, from_seq)
            .unwrap_or_default()
            .into_iter()
            .filter(|(seq, _)| *seq <= newest.seq)
            .map(|(_, op)| op.for_rules())
            .collect()
    }

    fn topic_key(&self) -> Option<String> {
        self.topic_key.clone()
    }
}

use std::collections::HashMap;

use sandbox::HostLookups;
use serde_json::Value;

/// Operations accepted so far in one topic, in the order they were written,
/// standing in for the causal past the app gives `validate`.
#[derive(Default)]
pub(crate) struct Accepted {
    ops: Vec<Value>,
    index_by_hash: HashMap<String, usize>,
}

impl Accepted {
    pub fn push(&mut self, op: Value) {
        let hash = op["hash"].as_str().unwrap_or_default().to_string();
        self.index_by_hash.insert(hash, self.ops.len());
        self.ops.push(op);
    }

    pub fn all(&self) -> &[Value] {
        &self.ops
    }
}

impl HostLookups for Accepted {
    fn get(&self, hash: &str) -> Option<Value> {
        self.index_by_hash
            .get(hash)
            .map(|index| self.ops[*index].clone())
    }

    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value> {
        let Some(&newest) = self.index_by_hash.get(hash) else {
            return Vec::new();
        };
        let author = &self.ops[newest]["author"];
        let log: Vec<Value> = self.ops[..=newest]
            .iter()
            .filter(|op| &op["author"] == author)
            .cloned()
            .collect();
        log[log.len().saturating_sub(max_ops)..].to_vec()
    }
}

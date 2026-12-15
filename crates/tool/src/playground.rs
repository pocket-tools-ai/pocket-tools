use std::{cell::RefCell, collections::HashMap};

use crate::{Op, OpHash, Rejection, Tool, TopicContext};
use serde_json::{Value, json};

/// A tool's rules applied to one topic kept in memory: operations written one
/// after the other are validated as the app validates them, and kept if
/// accepted.
///
/// Unlike in the app, where a rule sees only the causal past of the operation
/// it validates, every operation kept here is visible to the next: they are
/// written by people who have each seen everything before.
pub struct Playground<'a> {
    tool: &'a Tool,
    topic_type: String,
    ops: Vec<Op>,
    index_by_hash: HashMap<OpHash, usize>,
}

impl<'a> Playground<'a> {
    pub fn new(tool: &'a Tool, topic_type: &str) -> Self {
        Playground {
            tool,
            topic_type: topic_type.to_string(),
            ops: Vec::new(),
            index_by_hash: HashMap::new(),
        }
    }

    /// The verdict on the operation, keeping nothing.
    pub fn validate(&self, op: &Op) -> Result<(), Rejection> {
        self.tool.validate(&self.topic_type, op, self)
    }

    /// The verdict on the operation, and every hash its rules looked up with
    /// `ctx.get` or `ctx.getLog`, in order.
    pub fn validate_watching(&self, op: &Op) -> (Result<(), Rejection>, Vec<OpHash>) {
        let watching = Watching {
            playground: self,
            asked: RefCell::default(),
        };
        let verdict = self.tool.validate(&self.topic_type, op, &watching);
        (verdict, watching.asked.into_inner())
    }

    /// For an operation the rules accepted.
    pub fn keep(&mut self, op: Op) {
        self.index_by_hash.insert(op.hash, self.ops.len());
        self.ops.push(op);
    }

    /// What the topic accepted, oldest first.
    pub fn ops(&self) -> &[Op] {
        &self.ops
    }
}

impl TopicContext for Playground<'_> {
    fn get(&self, hash: &OpHash) -> Option<Value> {
        self.index_by_hash
            .get(hash)
            .map(|index| json!(self.ops[*index]))
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Vec<Value> {
        let Some(&newest) = self.index_by_hash.get(hash) else {
            return Vec::new();
        };
        let author = self.ops[newest].author;
        let log: Vec<Value> = self.ops[..=newest]
            .iter()
            .filter(|op| op.author == author)
            .map(|op| json!(op))
            .collect();
        log[log.len().saturating_sub(max_ops)..].to_vec()
    }
}

struct Watching<'a> {
    playground: &'a Playground<'a>,
    asked: RefCell<Vec<OpHash>>,
}

impl TopicContext for Watching<'_> {
    fn get(&self, hash: &OpHash) -> Option<Value> {
        self.asked.borrow_mut().push(*hash);
        self.playground.get(hash)
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Vec<Value> {
        self.asked.borrow_mut().push(*hash);
        self.playground.get_log(hash, max_ops)
    }
}

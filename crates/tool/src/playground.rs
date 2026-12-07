use std::{cell::RefCell, collections::HashMap};

use crate::{Op, Tool, TopicContext, ValidationError};
use serde_json::{Value, json};

/// A tool's rules applied to one topic kept in memory: operations written one
/// after the other are judged as the app judges them, and kept if accepted.
///
/// Unlike in the app, where a rule sees only the judged operation's causal
/// past, every operation kept here is visible to the next: they are written by
/// people who have each seen everything before.
pub struct Playground<'a> {
    tool: &'a Tool,
    topic_type: String,
    ops: Vec<Op>,
    index_by_hash: HashMap<String, usize>,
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

    /// Judges the operation against what the topic holds, and keeps it if
    /// accepted.
    pub fn write(&mut self, op: Op) -> Result<(), ValidationError> {
        self.validate(&op)?;
        self.keep(op);
        Ok(())
    }

    /// The verdict on the operation, keeping nothing.
    pub fn validate(&self, op: &Op) -> Result<(), ValidationError> {
        self.tool.validate(&self.topic_type, op, self)
    }

    /// The verdict on the operation, and every hash its rules looked up with
    /// `ctx.get` or `ctx.getLog`, in order.
    pub fn validate_watching(&self, op: &Op) -> (Result<(), ValidationError>, Vec<String>) {
        let watching = Watching {
            playground: self,
            asked: RefCell::default(),
        };
        let verdict = self.tool.validate(&self.topic_type, op, &watching);
        (verdict, watching.asked.into_inner())
    }

    /// For an operation already judged accepted, so its rules don't run again.
    pub fn keep(&mut self, op: Op) {
        self.index_by_hash.insert(op.hash.clone(), self.ops.len());
        self.ops.push(op);
    }

    /// What the topic accepted, oldest first.
    pub fn ops(&self) -> &[Op] {
        &self.ops
    }
}

impl TopicContext for Playground<'_> {
    fn get(&self, hash: &str) -> Option<Value> {
        self.index_by_hash
            .get(hash)
            .map(|index| json!(self.ops[*index]))
    }

    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value> {
        let Some(&newest) = self.index_by_hash.get(hash) else {
            return Vec::new();
        };
        let author = &self.ops[newest].author;
        let log: Vec<Value> = self.ops[..=newest]
            .iter()
            .filter(|op| &op.author == author)
            .map(|op| json!(op))
            .collect();
        log[log.len().saturating_sub(max_ops)..].to_vec()
    }
}

struct Watching<'a> {
    playground: &'a Playground<'a>,
    asked: RefCell<Vec<String>>,
}

impl TopicContext for Watching<'_> {
    fn get(&self, hash: &str) -> Option<Value> {
        self.asked.borrow_mut().push(hash.to_string());
        self.playground.get(hash)
    }

    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value> {
        self.asked.borrow_mut().push(hash.to_string());
        self.playground.get_log(hash, max_ops)
    }
}

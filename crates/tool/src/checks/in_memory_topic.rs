use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

use crate::{
    Author, InvalidReference, LookupError, MissingOp, OpHash, OperationLookup, RulesRejection,
    Tool, WrittenOp,
};

/// A tool's rules applied to one topic kept in memory, its operations
/// arriving one after the other: each validated as a device validates it,
/// then kept or refused by whoever plays it.
pub struct InMemoryTopic<'a> {
    tool: &'a Tool,
    topic_type: String,
    ops: Vec<(OpHash, WrittenOp)>,
    accepted_by_hash: HashMap<OpHash, AcceptedOpPosition>,
    logs: HashMap<Author, Vec<OpHash>>,
    refused: HashSet<OpHash>,
}

struct AcceptedOpPosition {
    index: usize,
    seq: u64,
}

impl<'a> InMemoryTopic<'a> {
    pub fn new(tool: &'a Tool, topic_type: &str) -> Self {
        InMemoryTopic {
            tool,
            topic_type: topic_type.to_string(),
            ops: Vec::new(),
            accepted_by_hash: HashMap::new(),
            logs: HashMap::new(),
            refused: HashSet::new(),
        }
    }

    /// The verdict on the operation, keeping nothing: none while it names
    /// one that was neither kept nor refused, which a device waits for.
    pub fn validate(&self, op: &WrittenOp) -> Result<Result<(), RulesRejection>, MissingOp> {
        self.tool.validate(&self.topic_type, op, self)
    }

    /// Every hash the operation's rules look up with `ctx.get` or
    /// `ctx.getLog`, in order, up to the first that is not kept: the rules
    /// stop there.
    pub fn hashes_looked_up_by_rules(&self, op: &WrittenOp) -> Vec<OpHash> {
        let watching = LookupRecorder {
            in_memory_topic: self,
            asked: RefCell::default(),
        };
        let _ = self.tool.validate(&self.topic_type, op, &watching);
        watching.asked.into_inner()
    }

    /// For an operation the rules accepted, signed as `hash`.
    pub fn add_accepted_op(&mut self, hash: OpHash, op: WrittenOp) {
        let log = self.logs.entry(op.author).or_default();
        let seq = log.len() as u64;
        log.push(hash);
        self.accepted_by_hash.insert(
            hash,
            AcceptedOpPosition {
                index: self.ops.len(),
                seq,
            },
        );
        self.ops.push((hash, op));
    }

    /// For an operation signed as `hash` that the rules refused: whatever
    /// names it from then on is refused too.
    pub fn record_refused_op(&mut self, hash: OpHash) {
        self.refused.insert(hash);
    }

    /// What the topic accepted, oldest first.
    pub fn ops(&self) -> &[(OpHash, WrittenOp)] {
        &self.ops
    }

    fn kept(&self, hash: &OpHash) -> Result<(&WrittenOp, u64), LookupError> {
        match self.accepted_by_hash.get(hash) {
            Some(kept) => Ok((&self.ops[kept.index].1, kept.seq)),
            None if self.refused.contains(hash) => {
                Err(InvalidReference::NamesRejectedOp(*hash).into())
            }
            None => Err(MissingOp(*hash).into()),
        }
    }
}

impl OperationLookup for InMemoryTopic<'_> {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError> {
        Ok(self.kept(hash)?.0.clone())
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, LookupError> {
        let (newest, seq) = self.kept(hash)?;
        let up_to_newest = &self.logs[&newest.author][..=seq as usize];
        Ok(up_to_newest[up_to_newest.len().saturating_sub(max_ops)..]
            .iter()
            .map(|logged| self.ops[self.accepted_by_hash[logged].index].1.clone())
            .collect())
    }
}

struct LookupRecorder<'a> {
    in_memory_topic: &'a InMemoryTopic<'a>,
    asked: RefCell<Vec<OpHash>>,
}

impl OperationLookup for LookupRecorder<'_> {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError> {
        self.asked.borrow_mut().push(*hash);
        self.in_memory_topic.get(hash)
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, LookupError> {
        self.asked.borrow_mut().push(*hash);
        self.in_memory_topic.get_log(hash, max_ops)
    }
}

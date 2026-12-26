use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

use crate::{
    Author, InvalidReference, MissingOp, OpHash, Rejection, Tool, TopicContext, Unanswered,
    WrittenOp,
};

/// A tool's rules applied to one topic kept in memory, its operations
/// arriving one after the other: each validated as a device validates it,
/// then kept or refused by whoever plays it.
pub struct Playground<'a> {
    tool: &'a Tool,
    topic_type: String,
    ops: Vec<(OpHash, WrittenOp)>,
    kept_by_hash: HashMap<OpHash, Kept>,
    logs: HashMap<Author, Vec<OpHash>>,
    refused: HashSet<OpHash>,
}

struct Kept {
    index: usize,
    seq: u64,
}

impl<'a> Playground<'a> {
    pub fn new(tool: &'a Tool, topic_type: &str) -> Self {
        Playground {
            tool,
            topic_type: topic_type.to_string(),
            ops: Vec::new(),
            kept_by_hash: HashMap::new(),
            logs: HashMap::new(),
            refused: HashSet::new(),
        }
    }

    /// The verdict on the operation, keeping nothing: none while it names
    /// one that was neither kept nor refused, which a device waits for.
    pub fn validate(&self, op: &WrittenOp) -> Result<Result<(), Rejection>, MissingOp> {
        self.tool.validate(&self.topic_type, op, self)
    }

    /// Every hash the operation's rules look up with `ctx.get` or
    /// `ctx.getLog`, in order, up to the first that is not kept: the rules
    /// stop there.
    pub fn hashes_looked_up_by_rules(&self, op: &WrittenOp) -> Vec<OpHash> {
        let watching = Watching {
            playground: self,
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
        self.kept_by_hash.insert(
            hash,
            Kept {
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

    fn kept(&self, hash: &OpHash) -> Result<(&WrittenOp, u64), Unanswered> {
        match self.kept_by_hash.get(hash) {
            Some(kept) => Ok((&self.ops[kept.index].1, kept.seq)),
            None if self.refused.contains(hash) => {
                Err(InvalidReference::NamesRejectedOp(*hash).into())
            }
            None => Err(MissingOp(*hash).into()),
        }
    }
}

impl TopicContext for Playground<'_> {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, Unanswered> {
        Ok(self.kept(hash)?.0.clone())
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, Unanswered> {
        let (newest, seq) = self.kept(hash)?;
        let up_to_newest = &self.logs[&newest.author][..=seq as usize];
        Ok(up_to_newest[up_to_newest.len().saturating_sub(max_ops)..]
            .iter()
            .map(|logged| self.ops[self.kept_by_hash[logged].index].1.clone())
            .collect())
    }
}

struct Watching<'a> {
    playground: &'a Playground<'a>,
    asked: RefCell<Vec<OpHash>>,
}

impl TopicContext for Watching<'_> {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, Unanswered> {
        self.asked.borrow_mut().push(*hash);
        self.playground.get(hash)
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, Unanswered> {
        self.asked.borrow_mut().push(*hash);
        self.playground.get_log(hash, max_ops)
    }
}

use std::{cell::RefCell, collections::HashMap};

use crate::{Author, CausalPast, OpHash, Rejection, Tool, TopicContext, WrittenOp};

/// A tool's rules applied to one topic kept in memory: each operation is
/// written on top of some of those kept, validated as a device validates it,
/// seeing only what its author had seen, and kept if accepted.
pub struct Playground<'a> {
    tool: &'a Tool,
    topic_type: String,
    ops: Vec<(OpHash, WrittenOp)>,
    kept_by_hash: HashMap<OpHash, Kept>,
    logs: HashMap<Author, Vec<OpHash>>,
    heads: Vec<OpHash>,
}

struct Kept {
    index: usize,
    seq: u64,
    seen_through_it: CausalPast,
}

impl<'a> Playground<'a> {
    pub fn new(tool: &'a Tool, topic_type: &str) -> Self {
        Playground {
            tool,
            topic_type: topic_type.to_string(),
            ops: Vec::new(),
            kept_by_hash: HashMap::new(),
            logs: HashMap::new(),
            heads: Vec::new(),
        }
    }

    /// The verdict on the operation written on top of `deps`, keeping
    /// nothing.
    pub fn validate(&self, op: &WrittenOp, deps: &[OpHash]) -> Result<(), Rejection> {
        let seen = self.seen_by(&op.author, deps);
        let seen_ops = SeenOps {
            playground: self,
            seen: &seen,
        };
        self.tool.validate(&self.topic_type, op, &seen_ops)
    }

    /// The verdict on the operation, and every hash its rules looked up with
    /// `ctx.get` or `ctx.getLog`, in order.
    pub fn validate_watching(
        &self,
        op: &WrittenOp,
        deps: &[OpHash],
    ) -> (Result<(), Rejection>, Vec<OpHash>) {
        let seen = self.seen_by(&op.author, deps);
        let watching = Watching {
            seen_ops: SeenOps {
                playground: self,
                seen: &seen,
            },
            asked: RefCell::default(),
        };
        let verdict = self.tool.validate(&self.topic_type, op, &watching);
        (verdict, watching.asked.into_inner())
    }

    /// For an operation the rules accepted on top of these `deps`, signed
    /// as `hash`.
    pub fn keep(&mut self, hash: OpHash, op: WrittenOp, deps: &[OpHash]) {
        let seen = self.seen_by(&op.author, deps);
        let log = self.logs.entry(op.author).or_default();
        let seq = log.len() as u64;
        log.push(hash);
        self.heads.retain(|head| !deps.contains(head));
        self.heads.push(hash);
        self.kept_by_hash.insert(
            hash,
            Kept {
                index: self.ops.len(),
                seq,
                seen_through_it: seen.with(op.author, seq),
            },
        );
        self.ops.push((hash, op));
    }

    /// What the topic accepted, oldest first.
    pub fn ops(&self) -> &[(OpHash, WrittenOp)] {
        &self.ops
    }

    /// The kept operations no other builds on: what whoever has seen
    /// everything writes on top of.
    pub fn heads(&self) -> &[OpHash] {
        &self.heads
    }

    // Whoever writes builds on their own previous operation too. A dep that
    // was not kept adds nothing: a device never validates an operation
    // before what it builds on is valid.
    fn seen_by(&self, author: &Author, deps: &[OpHash]) -> CausalPast {
        let previous = self.logs.get(author).and_then(|log| log.last());
        deps.iter()
            .chain(previous)
            .filter_map(|built_on| self.kept_by_hash.get(built_on))
            .flat_map(|built_on| built_on.seen_through_it.furthest_seen())
            .collect()
    }
}

struct SeenOps<'a> {
    playground: &'a Playground<'a>,
    seen: &'a CausalPast,
}

impl SeenOps<'_> {
    fn seen_op(&self, hash: &OpHash) -> Option<(&WrittenOp, u64)> {
        let kept = self.playground.kept_by_hash.get(hash)?;
        let (_, op) = &self.playground.ops[kept.index];
        self.seen
            .holds(&op.author, kept.seq)
            .then_some((op, kept.seq))
    }
}

impl TopicContext for SeenOps<'_> {
    fn get(&self, hash: &OpHash) -> Option<WrittenOp> {
        self.seen_op(hash).map(|(op, _)| op.clone())
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Vec<WrittenOp> {
        let Some((newest, seq)) = self.seen_op(hash) else {
            return Vec::new();
        };
        let up_to_newest = &self.playground.logs[&newest.author][..=seq as usize];
        up_to_newest[up_to_newest.len().saturating_sub(max_ops)..]
            .iter()
            .map(|logged| {
                let (_, op) = &self.playground.ops[self.playground.kept_by_hash[logged].index];
                op.clone()
            })
            .collect()
    }
}

struct Watching<'a> {
    seen_ops: SeenOps<'a>,
    asked: RefCell<Vec<OpHash>>,
}

impl TopicContext for Watching<'_> {
    fn get(&self, hash: &OpHash) -> Option<WrittenOp> {
        self.asked.borrow_mut().push(*hash);
        self.seen_ops.get(hash)
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Vec<WrittenOp> {
        self.asked.borrow_mut().push(*hash);
        self.seen_ops.get_log(hash, max_ops)
    }
}

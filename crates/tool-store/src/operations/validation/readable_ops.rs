use rusqlite::Connection;
use tool::{
    InvalidReference, MissingOp, OpHash, RulesHash, TopicContext, TopicId, Unanswered, WrittenOp,
};

use super::queries::{self, StoredOp};
use crate::Status;

/// What a validate function may look at: the valid operations of `topic`
/// written under `readable_rules`.
pub struct ReadableOps<'a> {
    pub connection: &'a Connection,
    pub topic: &'a TopicId,
    /// The rules of the operation being validated, or drafted, and every
    /// earlier rules: a rule never has to read what later rules accepted.
    pub readable_rules: &'a [RulesHash],
}

impl ReadableOps<'_> {
    // Every device answers alike for an operation with its final status, and
    // for one in another topic: positions are counted in the logs of this
    // one. Any other it may not have, or judge otherwise later.
    fn readable(&self, hash: &OpHash) -> Result<StoredOp, Unanswered> {
        let Ok(Some(stored)) = queries::op(self.connection, hash) else {
            return Err(MissingOp(*hash).into());
        };
        if stored.topic != *self.topic {
            return Err(InvalidReference::NamesOpOfAnotherTopic(*hash).into());
        }
        match stored.status {
            Status::Received => Err(MissingOp(*hash).into()),
            Status::Rejected => Err(InvalidReference::NamesRejectedOp(*hash).into()),
            Status::Valid if !self.readable_rules.contains(&stored.op.written.rules) => {
                Err(InvalidReference::NamesOpUnderLaterRules(*hash).into())
            }
            Status::Valid => Ok(stored),
        }
    }
}

impl TopicContext for ReadableOps<'_> {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, Unanswered> {
        Ok(self.readable(hash)?.op.written)
    }

    // A valid operation's log is valid up to it, each under the same rules
    // as the next or earlier ones: what comes before it is readable too.
    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, Unanswered> {
        let newest = self.readable(hash)?;
        let from_seq = (newest.seq + 1).saturating_sub(max_ops as u64);
        let log = queries::log_range(
            self.connection,
            &newest.topic,
            &newest.op.written.author,
            from_seq,
            newest.seq + 1,
        )
        .map_err(|_| MissingOp(*hash))?;
        Ok(log.into_iter().map(|(_, op)| op.written).collect())
    }
}

use std::cell::RefCell;

use rusqlite::Connection;
use tool::{
    InvalidReference, MissingOp, OpHash, RulesHash, TopicContext, TopicId, Unanswered, WrittenOp,
};

use super::queries::{self, StoredOp};
use crate::{DatabaseError, Status};

/// What a validate function may look at: the valid operations of `topic`
/// written under `readable_rules`, the rules of the operation being
/// validated or drafted and every earlier rules: a rule never has to read
/// what later rules accepted.
pub(crate) struct ReadableOps<'a> {
    connection: &'a Connection,
    topic: &'a TopicId,
    readable_rules: &'a [RulesHash],
    // A lookup the database fails to answer stops the rule as a missing
    // operation does, but no verdict may come of it: the caller takes the
    // error instead, and the transaction is rolled back.
    database_error: RefCell<Option<DatabaseError>>,
}

impl<'a> ReadableOps<'a> {
    pub(crate) fn new(
        connection: &'a Connection,
        topic: &'a TopicId,
        readable_rules: &'a [RulesHash],
    ) -> Self {
        ReadableOps {
            connection,
            topic,
            readable_rules,
            database_error: RefCell::new(None),
        }
    }

    /// The first lookup the database failed, if any: whatever the rule
    /// decided after it counts for nothing.
    pub(crate) fn failed(self) -> Result<(), DatabaseError> {
        match self.database_error.into_inner() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn answered<T>(&self, hash: &OpHash, read: Result<T, DatabaseError>) -> Result<T, Unanswered> {
        read.map_err(|error| {
            self.database_error.borrow_mut().get_or_insert(error);
            MissingOp(*hash).into()
        })
    }

    // Every device answers alike for an operation of this topic with its
    // final status. One of another topic is never answered, as on a device
    // that lacks it: a device that does not follow that topic can't tell
    // it from one of this topic that has not arrived.
    fn readable(&self, hash: &OpHash) -> Result<StoredOp, Unanswered> {
        let stored = self.answered(hash, queries::op(self.connection, hash))?;
        let Some(stored) = stored.filter(|stored| stored.topic == *self.topic) else {
            return Err(MissingOp(*hash).into());
        };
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
        );
        let log = self.answered(hash, log)?;
        Ok(log.into_iter().map(|(_, op)| op.written).collect())
    }
}

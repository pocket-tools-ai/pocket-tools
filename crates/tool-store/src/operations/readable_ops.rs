use std::cell::RefCell;

use rusqlite::Connection;
use tool::{
    InvalidReference, LookupError, MissingOp, OpHash, OperationLookup, RulesHash, TopicId,
    WrittenOp,
};

use super::queries::{self, StoredOp};
use crate::Status;

/// Only what was written under the same rules or earlier ones: a rule never has
/// to read what later rules accepted.
pub(crate) struct ReadableOps<'a> {
    connection: &'a Connection,
    topic: &'a TopicId,
    readable_rules: &'a [RulesHash],
    // A lookup the database fails to answer looks to the rule like a missing
    // operation, so this error must win over any verdict.
    database_error: RefCell<Option<rusqlite::Error>>,
}

impl ReadableOps<'_> {
    pub(crate) fn with_readable_ops<T>(
        connection: &Connection,
        topic: &TopicId,
        rules_oldest_first: &[RulesHash],
        rules: &RulesHash,
        ask: impl FnOnce(&ReadableOps<'_>) -> T,
    ) -> rusqlite::Result<T> {
        let readable = ReadableOps {
            connection,
            topic,
            readable_rules: readable_under(rules_oldest_first, rules),
            database_error: RefCell::new(None),
        };
        let answer = ask(&readable);
        match readable.database_error.into_inner() {
            Some(error) => Err(error),
            None => Ok(answer),
        }
    }

    fn record_database_error<T>(
        &self,
        hash: &OpHash,
        read: rusqlite::Result<T>,
    ) -> Result<T, LookupError> {
        read.map_err(|error| {
            self.database_error.borrow_mut().get_or_insert(error);
            MissingOp(*hash).into()
        })
    }

    // An operation of another topic is never answered, even if this device has
    // it: a device that does not follow that topic can't tell it from one that
    // has not arrived, and every device must answer alike.
    fn readable(&self, hash: &OpHash) -> Result<StoredOp, LookupError> {
        let stored = self.record_database_error(hash, queries::op(self.connection, hash))?;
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

impl OperationLookup for ReadableOps<'_> {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError> {
        Ok(self.readable(hash)?.op.written)
    }

    // All before a readable operation in its log is readable too: it is valid,
    // and under the same rules or earlier ones.
    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, LookupError> {
        let newest = self.readable(hash)?;
        let from_seq = (newest.seq + 1).saturating_sub(max_ops as u64);
        let log = queries::log_range(
            self.connection,
            &newest.topic,
            &newest.op.written.author,
            from_seq,
            newest.seq + 1,
        );
        let log = self.record_database_error(hash, log)?;
        Ok(log.into_iter().map(|(_, op)| op.written).collect())
    }
}

fn readable_under<'a>(rules_oldest_first: &'a [RulesHash], rules: &RulesHash) -> &'a [RulesHash] {
    match rules_oldest_first
        .iter()
        .position(|published| published == rules)
    {
        Some(place) => &rules_oldest_first[..=place],
        None => &[],
    }
}

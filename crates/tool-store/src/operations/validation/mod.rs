//! The steps every operation goes through, in order, before a tool sees it.
//! Each only reads: what they decide together is written once, as the
//! operation's status or the operation it waits for, here.

mod place_in_log;
mod readable_ops;
mod rules;

use rusqlite::Connection;
use tool::{MissingOp, OpHash, RulesHash, Tool};

use super::queries::{self, StoredOp};
use crate::{
    DatabaseError, Status, StoreError,
    held::{HeldOps, Verdict, validate_woken},
    topics, versions,
};
pub(crate) use readable_ops::ReadableOps;
pub(crate) use rules::{readable_under, validate_after_previous};

macro_rules! step {
    ($verdict:expr) => {
        match $verdict {
            Verdict::Ready => {}
            waiting_or_rejected => return Ok(waiting_or_rejected),
        }
    };
}

/// Validates the operations of the tool's own topics, by the versions this
/// device has when it is made: none arrives while it validates.
pub(crate) struct ByTheToolsRules<'a> {
    tool: &'a Tool,
    rules_oldest_first: Vec<RulesHash>,
}

impl<'a> ByTheToolsRules<'a> {
    pub(crate) fn new(tool: &'a Tool, connection: &Connection) -> Result<Self, DatabaseError> {
        Ok(ByTheToolsRules {
            tool,
            rules_oldest_first: versions::store::rules_in_order(connection, tool.genesis())?,
        })
    }

    /// Validates the held operations that name any of `rules`, which a
    /// version of the tool now has or a bundle now carries, and whatever
    /// builds on them. Gives those that became valid, in the order they did.
    pub(crate) fn validate_held_naming(
        &self,
        connection: &Connection,
        rules: &[RulesHash],
    ) -> Result<Vec<StoredOp>, StoreError> {
        let mut woken = Vec::new();
        for rules in rules {
            woken.extend(queries::held_naming(connection, rules)?);
        }
        validate_woken(self, connection, woken)
    }

    /// As `validate_held_naming`, for every set of rules the tool has had.
    pub(crate) fn validate_held_naming_any_rules(
        &self,
        connection: &Connection,
    ) -> Result<Vec<StoredOp>, StoreError> {
        self.validate_held_naming(connection, &self.rules_oldest_first)
    }

    /// The steps before an operation's own rules are asked: first of all
    /// finding them, the ones it names, which the author may not have
    /// published yet as far as this device knows.
    fn validate_what_it_builds_on(
        &self,
        connection: &Connection,
        stored: &StoredOp,
    ) -> Result<Verdict, StoreError> {
        step!(place_in_log::validate_unforked(connection, stored)?);
        step!(rules::find(self.tool, &self.rules_oldest_first, stored));
        let previous = queries::previous_in_log(connection, stored)?;
        step!(place_in_log::by_the_previous(previous.as_deref()));
        Ok(rules::validate_after_previous(
            &self.rules_oldest_first,
            &stored.op.written.rules,
            previous.as_deref().and_then(<[_]>::first),
        ))
    }

    /// Asked once the one before it in its author's log is valid.
    fn validate_by_its_rules(
        &self,
        connection: &Connection,
        topic_type: &str,
        stored: &StoredOp,
    ) -> Result<Result<Verdict, MissingOp>, DatabaseError> {
        let readable_ops = ReadableOps::new(
            connection,
            &stored.topic,
            rules::readable_under(&self.rules_oldest_first, &stored.op.written.rules),
        );
        let verdict = self
            .tool
            .validate(topic_type, &stored.op.written, &readable_ops);
        readable_ops.failed()?;
        Ok(verdict.map(|verdict| match verdict {
            Ok(()) => Verdict::Ready,
            Err(_) => Verdict::Rejected,
        }))
    }
}

impl HeldOps for ByTheToolsRules<'_> {
    type Op = StoredOp;

    fn validate_if_not_held(
        &self,
        connection: &Connection,
        hash: &OpHash,
    ) -> Result<Option<(StoredOp, Status)>, StoreError> {
        let Some(stored) = queries::op(connection, hash)? else {
            return Ok(None);
        };
        if stored.status.is_final() {
            return Ok(None);
        }
        let Some(topic_type) = topics::topic_type(connection, &stored.topic)? else {
            return Ok(None);
        };
        let verdict = match self.validate_what_it_builds_on(connection, &stored)? {
            Verdict::Ready => match self.validate_by_its_rules(connection, &topic_type, &stored)? {
                Ok(verdict) => verdict,
                Err(MissingOp(missing)) => {
                    queries::set_waiting_for(connection, hash, &missing)?;
                    return Ok(None);
                }
            },
            verdict => verdict,
        };
        let status = match verdict {
            Verdict::Waiting => return Ok(None),
            Verdict::Ready => {
                queries::set_valid(connection, hash)?;
                Status::Valid
            }
            Verdict::Rejected => {
                queries::set_rejected(connection, hash)?;
                Status::Rejected
            }
        };
        Ok(Some((StoredOp { status, ..stored }, status)))
    }

    fn building_on(
        &self,
        connection: &Connection,
        op: &StoredOp,
    ) -> Result<Vec<OpHash>, StoreError> {
        Ok(queries::building_on(connection, op)?)
    }
}

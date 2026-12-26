//! The steps every operation goes through, in order, before a tool sees it.
//! Each only reads: what they decide together is written once, as the
//! operation's status or the operation it waits for, here.

use rusqlite::Connection;
use tool::{MissingOp, OpHash, RulesHash, Tool};

use super::{
    ReadableOps,
    queries::{self, PreviousOp, StoredOp},
};
use crate::{
    Status, StoreError, topics,
    validation_order::{TopicValidator, Verdict, validate_with_dependents},
    versions,
};

macro_rules! step {
    ($verdict:expr) => {
        match $verdict {
            Verdict::Ready => {}
            waiting_or_rejected => return Ok(waiting_or_rejected),
        }
    };
}

/// Validates the operations of the tool's own topics by the tool's rules, with
/// the versions this device has when it is made: none arrives while it
/// validates.
pub(crate) struct ToolTopicsValidator<'a> {
    tool: &'a Tool,
    pub(crate) rules_oldest_first: Vec<RulesHash>,
}

impl<'a> ToolTopicsValidator<'a> {
    pub(crate) fn new(tool: &'a Tool, connection: &Connection) -> rusqlite::Result<Self> {
        Ok(ToolTopicsValidator {
            tool,
            rules_oldest_first: versions::store::published_rules_oldest_first(
                connection,
                tool.genesis(),
            )?,
        })
    }

    /// Validates the waiting operations that name any of `rules`, which a
    /// version of the tool now has or a bundle now carries, and whatever
    /// builds on them. Gives those that became valid, in the order they did.
    pub(crate) fn validate_waiting_for_rules(
        &self,
        connection: &Connection,
        rules: &[RulesHash],
    ) -> Result<Vec<StoredOp>, StoreError> {
        let mut to_validate = Vec::new();
        for rules in rules {
            to_validate.extend(queries::waiting_for_rules(connection, rules)?);
        }
        validate_with_dependents(self, connection, to_validate)
    }

    /// The steps before an operation's own rules are asked: first of all
    /// finding them, the ones it names, which the author may not have
    /// published yet as far as this device knows.
    fn validate_dependencies(
        &self,
        connection: &Connection,
        stored: &StoredOp,
    ) -> Result<Verdict, StoreError> {
        step!(reject_if_forked(connection, stored)?);
        step!(find_rules(self.tool, &self.rules_oldest_first, stored));
        let previous = queries::previous_in_log(connection, stored)?;
        step!(verdict_from_previous(previous.as_deref()));
        Ok(validate_after_previous(
            &self.rules_oldest_first,
            &stored.op.written.rules,
            previous.as_deref().and_then(<[_]>::first),
        ))
    }

    /// Asked once the one before it in its author's log is valid.
    fn validate_by_tool_rules(
        &self,
        connection: &Connection,
        topic_type: &str,
        stored: &StoredOp,
    ) -> rusqlite::Result<Result<Verdict, MissingOp>> {
        let verdict = ReadableOps::with_readable_ops(
            connection,
            &stored.topic,
            &self.rules_oldest_first,
            &stored.op.written.rules,
            |readable| self.tool.validate(topic_type, &stored.op.written, readable),
        )?;
        Ok(verdict.map(|verdict| match verdict {
            Ok(()) => Verdict::Ready,
            Err(_) => Verdict::Rejected,
        }))
    }
}

impl TopicValidator for ToolTopicsValidator<'_> {
    type Op = StoredOp;

    fn validate_if_ready(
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
        let verdict = match self.validate_dependencies(connection, &stored)? {
            Verdict::Ready => {
                match self.validate_by_tool_rules(connection, &topic_type, &stored)? {
                    Ok(verdict) => verdict,
                    Err(MissingOp(missing)) => {
                        queries::set_waiting_for(connection, hash, &missing)?;
                        return Ok(None);
                    }
                }
            }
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

    fn dependents_of(
        &self,
        connection: &Connection,
        op: &StoredOp,
    ) -> Result<Vec<OpHash>, StoreError> {
        Ok(queries::dependents_of(connection, op)?)
    }
}

/// Refuses an operation at a place in its author's log that holds another:
/// the author signed two there, and which one counts would otherwise
/// depend on which one a device got first. Whatever comes after them in
/// the log is refused with them.
fn reject_if_forked(connection: &Connection, stored: &StoredOp) -> rusqlite::Result<Verdict> {
    let here = queries::at_place_in_log(
        connection,
        &stored.topic,
        &stored.op.written.author,
        stored.seq,
    )?;
    Ok(if here.len() > 1 {
        Verdict::Rejected
    } else {
        Verdict::Ready
    })
}

/// Finds the rules a received operation is validated under, before anything
/// else looks at it: the ones it names, once the tool's author has published
/// a version with them and this device's bundle carries them, as today's or
/// as earlier ones. It waits while no version with them has arrived, or
/// they are not in this device's bundle yet: it is newer than the bundle.
fn find_rules(tool: &Tool, rules_oldest_first: &[RulesHash], stored: &StoredOp) -> Verdict {
    let named = stored.op.written.rules;
    if !rules_oldest_first.contains(&named) || tool.rules(&named).is_none() {
        return Verdict::Waiting;
    }
    Verdict::Ready
}

/// Waits until what is before it in its author's log has arrived and is
/// valid, refused if any of it was refused. Ready at once for the first of
/// a log.
fn verdict_from_previous(previous: Option<&[PreviousOp]>) -> Verdict {
    match previous {
        None => Verdict::Ready,
        Some([]) => Verdict::Waiting,
        Some(previous) => {
            Verdict::from_dependencies(previous.iter().map(|previous_op| Some(previous_op.status)))
        }
    }
}

/// Refuses an operation written under `rules`, earlier rules than its
/// author's previous one: tightened rules can't be got around by writing
/// under the old ones. Rules never come back once replaced, so the rules
/// two operations name say which was written after more rule changes.
/// Called once the operation's rules are found and the previous one is
/// valid.
pub(crate) fn validate_after_previous(
    rules_oldest_first: &[RulesHash],
    rules: &RulesHash,
    previous: Option<&PreviousOp>,
) -> Verdict {
    let place = |rules: &RulesHash| {
        rules_oldest_first
            .iter()
            .position(|published| published == rules)
    };
    let after_later = previous.is_some_and(|previous| place(&previous.rules) > place(rules));
    if after_later {
        Verdict::Rejected
    } else {
        Verdict::Ready
    }
}

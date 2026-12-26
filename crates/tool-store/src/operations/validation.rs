use rusqlite::Connection;
use tool::{MissingOp, OpHash, RulesHash, Tool};

use super::{
    ReadableOps,
    queries::{self, StatusAndRules, StoredOp},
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

/// Made for one transaction: it reads the published rules only once.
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

    fn validate_dependencies(
        &self,
        connection: &Connection,
        stored: &StoredOp,
    ) -> Result<Verdict, StoreError> {
        step!(reject_if_forked(connection, stored)?);
        step!(wait_for_known_rules(
            self.tool,
            &self.rules_oldest_first,
            stored
        ));
        let previous = queries::previous_in_log(connection, stored)?;
        step!(verdict_from_previous(previous.as_deref()));
        Ok(validate_after_previous(
            &self.rules_oldest_first,
            &stored.op.written.rules,
            previous.as_deref().and_then(<[_]>::first),
        ))
    }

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

/// Which of the two counts would otherwise depend on which a device got first.
fn reject_if_forked(connection: &Connection, stored: &StoredOp) -> rusqlite::Result<Verdict> {
    let here = queries::ops_at_seq(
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

/// Waits for rules no published version has yet, or that only a newer bundle
/// than this device's carries.
fn wait_for_known_rules(
    tool: &Tool,
    rules_oldest_first: &[RulesHash],
    stored: &StoredOp,
) -> Verdict {
    let named = stored.op.written.rules;
    if !rules_oldest_first.contains(&named) || tool.rules(&named).is_none() {
        return Verdict::Waiting;
    }
    Verdict::Ready
}

fn verdict_from_previous(previous: Option<&[StatusAndRules]>) -> Verdict {
    match previous {
        None => Verdict::Ready,
        Some([]) => Verdict::Waiting,
        Some(previous) => {
            Verdict::from_dependencies(previous.iter().map(|previous_op| Some(previous_op.status)))
        }
    }
}

/// Refuses going back to earlier rules than those of the previous operation, so
/// tightened rules can't be got around.
pub(crate) fn validate_after_previous(
    rules_oldest_first: &[RulesHash],
    rules: &RulesHash,
    previous: Option<&StatusAndRules>,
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

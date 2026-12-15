use rusqlite::Connection;
use tool::{OpHash, RulesHash, Tool};

use super::{
    Verdict,
    queries::{self, StoredOp},
};
use crate::DatabaseError;

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error("it builds on {0}, which was written after a later change of the rules")]
    BuildsOnLater(OpHash),
    #[error("its author wrote it under earlier rules than what they wrote before it")]
    GoesBackToEarlier,
}

/// Finds the rules a received operation is validated under, before anything
/// else looks at it: the ones it names, once the tool's author has published
/// a version with them and this device's bundle carries them, as today's or
/// as earlier ones. It waits while no version with them has arrived, or
/// they are not in this device's bundle yet: it is newer than the bundle.
/// `in_order` are the rules the tool has had, oldest first.
pub fn find(tool: &Tool, in_order: &[RulesHash], stored: &StoredOp) -> Verdict<Rejection> {
    let named = stored.received.op.rules;
    if !in_order.contains(&named) || tool.rules(&named).is_none() {
        return Verdict::Waiting;
    }
    Verdict::Ready
}

/// Refuses an operation that builds on one written after a later change of
/// the rules, its author's own previous one included: a rule never has to
/// read what later rules accepted, through `ctx.get` or `ctx.getLog`, and
/// tightened rules can't be got around by writing under the old ones. Rules
/// never come back once replaced, so the rules two operations name say which
/// was written after more rule changes. Called once the operation's rules
/// are found and everything it depends on is valid.
pub fn validate_dependencies(
    connection: &Connection,
    in_order: &[RulesHash],
    stored: &StoredOp,
) -> Result<Verdict<Rejection>, DatabaseError> {
    let received = &stored.received;
    let place = |rules: RulesHash| in_order.iter().position(|published| *published == rules);
    let own = place(received.op.rules);
    if received.seq > 0 {
        let previous = queries::rules_in_log(
            connection,
            &stored.topic,
            &received.op.author,
            received.seq - 1,
        )?;
        if previous.and_then(place) > own {
            return Ok(Verdict::Rejected(Rejection::GoesBackToEarlier));
        }
    }
    for dependency in &received.deps {
        let built_on = queries::op(connection, dependency)?.map(|stored| stored.received.op.rules);
        if built_on.and_then(place) > own {
            return Ok(Verdict::Rejected(Rejection::BuildsOnLater(*dependency)));
        }
    }
    Ok(Verdict::Ready)
}

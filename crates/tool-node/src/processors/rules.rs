use tool::{RulesHash, Tool};

use crate::{Database, DatabaseError, Status, StoredOp, versions};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error("it does not say which rules it was written under")]
    NoRules,
    #[error("it builds on {0}, which was written after a later change of the rules")]
    BuildsOnLaterRules(String),
    #[error("its author wrote it under earlier rules than what they wrote before it")]
    GoesBackToEarlierRules,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The rules it names are the tool's, and this device has them.
    Found,
    /// No version with the rules it names has arrived, or they are not in
    /// this device's bundle yet: it is newer than the bundle.
    Waiting,
    Rejected(Rejection),
}

/// Finds the rules a received operation is judged under, before anything
/// else looks at it: the ones it names, once the tool's author has published
/// a version with them and this device's bundle carries them, as today's or
/// as earlier ones.
pub fn find(
    database: &Database,
    tool: &Tool,
    received: &StoredOp,
) -> Result<Verdict, DatabaseError> {
    // Nothing that is not a hash will ever be a version's rules: refused
    // now, so it does not wait forever.
    let Ok(named) = received.op.rules.parse::<RulesHash>() else {
        database.set_status(&received.op.hash, Status::Rejected)?;
        return Ok(Verdict::Rejected(Rejection::NoRules));
    };
    let published = versions::rules_in_order(database, tool)?;
    if !published.contains(&named) || tool.rules(&named).is_none() {
        return Ok(Verdict::Waiting);
    }
    Ok(Verdict::Found)
}

/// Refuses an operation that builds on one written after a later change of
/// the rules, its author's own previous one included: a rule never has to
/// read what later rules accepted, through `ctx.get` or `ctx.getLog`, and
/// tightened rules can't be got around by writing under the old ones. Rules
/// never come back once replaced, so the rules two operations name say which
/// was written after more rule changes. Called once the operation's rules
/// are found and everything it depends on is valid.
pub fn check_dependencies(
    database: &Database,
    tool: &Tool,
    received: &StoredOp,
) -> Result<Result<(), Rejection>, DatabaseError> {
    let in_order = versions::rules_in_order(database, tool)?;
    let place = |rules: &str| {
        let rules = rules.parse::<RulesHash>().ok()?;
        in_order.iter().position(|published| *published == rules)
    };
    let own = place(&received.op.rules);
    let reject = |rejection: Rejection| {
        database.set_status(&received.op.hash, Status::Rejected)?;
        Ok(Err(rejection))
    };
    if received.seq > 0 {
        let previous =
            database.rules_in_log(&received.topic, &received.op.author, received.seq - 1)?;
        if previous.and_then(|rules| place(&rules)) > own {
            return reject(Rejection::GoesBackToEarlierRules);
        }
    }
    for dependency in &received.op.deps {
        let built_on = database.op(dependency)?.map(|stored| stored.op.rules);
        if built_on.and_then(|rules| place(&rules)) > own {
            return reject(Rejection::BuildsOnLaterRules(dependency.clone()));
        }
    }
    Ok(Ok(()))
}

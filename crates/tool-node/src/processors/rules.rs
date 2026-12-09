use tool::Tool;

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
    /// The rules it names are the tool's, and when they became so is noted.
    Found,
    /// No version with the rules it names has arrived, or they are not in
    /// this device's bundle yet: it is newer than the bundle.
    Waiting,
    Rejected(Rejection),
}

/// Finds the rules a received operation is judged under, before anything
/// else looks at it: the ones it names, once the tool's author has published
/// a version with them and this device's bundle carries them, as today's or
/// as earlier ones. Rules never come back once replaced, so they also say
/// how many rule changes came before the operation.
pub fn find(
    database: &Database,
    tool: &Tool,
    received: &StoredOp,
) -> Result<Verdict, DatabaseError> {
    let named = &received.op.rules;
    if named.is_empty() {
        database.set_status(&received.op.hash, Status::Rejected)?;
        return Ok(Verdict::Rejected(Rejection::NoRules));
    }
    let versions = versions::read(database, tool)?;
    let Some(version) = versions.iter().find(|version| &version.rules == named) else {
        return Ok(Verdict::Waiting);
    };
    if tool.rules(named).is_none() {
        return Ok(Verdict::Waiting);
    }
    database.set_era(&received.op.hash, version.era)?;
    Ok(Verdict::Found)
}

/// Refuses an operation that builds on one written after a later change of
/// the rules, its author's own previous one included: a rule never has to
/// read what later rules accepted, through `ctx.get` or `ctx.getLog`. Called
/// once everything it depends on is valid.
pub fn check_dependencies(
    database: &Database,
    received: &StoredOp,
) -> Result<Result<(), Rejection>, DatabaseError> {
    let era = database.era(&received.op.hash)?.unwrap_or(0);
    if received.seq > 0 {
        let previous =
            database.era_in_log(&received.topic, &received.op.author, received.seq - 1)?;
        if previous.unwrap_or(0) > era {
            database.set_status(&received.op.hash, Status::Rejected)?;
            return Ok(Err(Rejection::GoesBackToEarlierRules));
        }
    }
    for dependency in &received.op.deps {
        if database.era(dependency)?.unwrap_or(0) > era {
            let rejection = Rejection::BuildsOnLaterRules(dependency.clone());
            database.set_status(&received.op.hash, Status::Rejected)?;
            return Ok(Err(rejection));
        }
    }
    Ok(Ok(()))
}

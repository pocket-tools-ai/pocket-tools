use tool::Tool;

use crate::{Database, DatabaseError, Status, StoredOp, versions};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error("it does not say which version of the tool it was written under")]
    NoVersion,
    #[error("{0} is not a version of the tool")]
    NotAVersion(String),
    #[error("it builds on {0}, which was written after a later change of the rules")]
    BuildsOnLaterRules(String),
    #[error("its author wrote it under earlier rules than what they wrote before it")]
    GoesBackToEarlierRules,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The rules it is judged under are attached.
    Attached,
    /// The version it names has not arrived, or its rules are not in this
    /// device's bundle yet: it is newer than the bundle.
    Waiting,
    Rejected(Rejection),
}

/// Finds the rules a received operation is judged under, before anything
/// else looks at it: the version it names says which, and the tool's bundle
/// carries them, today's or earlier ones.
pub fn attach(
    database: &Database,
    tool: &Tool,
    received: &StoredOp,
) -> Result<Verdict, DatabaseError> {
    let named = &received.op.rules_hash;
    if named.is_empty() {
        return reject(database, received, Rejection::NoVersion);
    }
    let versions = versions::read(database, tool)?;
    let Some(version) = versions.iter().find(|version| &version.hash == named) else {
        // Something else has that hash, or the tool author's version was refused.
        return match database.op(named)? {
            Some(other) if other.status.is_final() => {
                reject(database, received, Rejection::NotAVersion(named.clone()))
            }
            _ => Ok(Verdict::Waiting),
        };
    };
    if tool.rules(&version.rules).is_none() {
        return Ok(Verdict::Waiting);
    }
    database.set_rules(&received.op.hash, &version.rules, version.era)?;
    Ok(Verdict::Attached)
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

fn reject(
    database: &Database,
    received: &StoredOp,
    rejection: Rejection,
) -> Result<Verdict, DatabaseError> {
    database.set_status(&received.op.hash, Status::Rejected)?;
    Ok(Verdict::Rejected(rejection))
}

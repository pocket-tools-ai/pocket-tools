//! The steps every operation goes through, in order, before a tool sees it.
//! Each only reads: what they decide together is written once, as the
//! operation's status, here.

pub mod dependencies;
pub mod rules;

mod causal_past;

pub use causal_past::CausalPast;
use tool::VERSIONS_TOPIC_TYPE;

use super::ToolStore;
use crate::{Database, NodeError, Status, StoredOp, versions};

/// What one step decides about an operation.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict<Rejection> {
    /// The next step may look at it.
    Ready,
    /// Something it needs has not arrived or is not final yet.
    Waiting,
    Rejected(Rejection),
}

// Why a step refused is not kept: nothing reads it, only the status.
macro_rules! step {
    ($verdict:expr) => {
        match $verdict {
            Verdict::Ready => {}
            Verdict::Waiting => return Ok(Verdict::Waiting),
            Verdict::Rejected(_) => return Ok(Verdict::Rejected(())),
        }
    };
}

impl ToolStore {
    /// Pushes every unfinished operation as far as it can go, again and again
    /// while that lets others move: one becoming final can free those waiting
    /// on it, in its topic or, if it is a version, in any other. Gives those
    /// that became valid, in the order they did.
    pub(super) fn validate_pending(&self, database: &Database) -> Result<Vec<StoredOp>, NodeError> {
        let mut became_valid = Vec::new();
        loop {
            let mut any_became_final = false;
            for hash in database.unfinished()? {
                let Some(status) = self.validate_one(database, &hash)? else {
                    continue;
                };
                any_became_final = true;
                if status == Status::Valid {
                    became_valid.extend(database.op(&hash)?);
                }
            }
            if !any_became_final {
                return Ok(became_valid);
            }
        }
    }

    /// The operation's final status, if it got one: accepted or refused.
    /// None while it still waits for what it depends on. Its status is
    /// written here and nowhere else.
    fn validate_one(&self, database: &Database, hash: &str) -> Result<Option<Status>, NodeError> {
        let Some(received) = database.op(hash)? else {
            return Ok(None);
        };
        let Some(topic_type) = database.topic_type(&received.topic)? else {
            return Ok(None);
        };
        let verdict = if topic_type == VERSIONS_TOPIC_TYPE {
            self.validate_in_versions(database, &received)?
        } else {
            self.validate_by_the_tools_rules(database, &topic_type, &received)?
        };
        let status = match verdict {
            Verdict::Waiting => return Ok(None),
            Verdict::Ready => Status::Valid,
            Verdict::Rejected(()) => Status::Rejected,
        };
        database.set_status(&received.op.hash, status)?;
        Ok(Some(status))
    }

    /// An operation of the tool's own topics, step by step: first of all the
    /// rules that validate it, the ones it names, which the author may not
    /// have published yet as far as this device knows.
    fn validate_by_the_tools_rules(
        &self,
        database: &Database,
        topic_type: &str,
        received: &StoredOp,
    ) -> Result<Verdict<()>, NodeError> {
        let in_order = versions::rules_in_order(database, &self.tool, self.genesis())?;
        step!(rules::find(&self.tool, &in_order, received));
        step!(dependencies::check(database, received)?);
        step!(rules::check_dependencies(database, &in_order, received)?);
        let causal_past = CausalPast {
            database,
            deps: &received.op.deps,
        };
        step!(
            self.tool
                .validate(topic_type, &received.op, &causal_past)
                .map_or_else(Verdict::Rejected, |()| Verdict::Ready)
        );
        Ok(Verdict::Ready)
    }

    /// An operation of the versions topic: validated by the app's own rules,
    /// the same whatever the tool's. Like any operation, it waits for the one
    /// before it in its author's log, and is refused if that one was.
    fn validate_in_versions(
        &self,
        database: &Database,
        received: &StoredOp,
    ) -> Result<Verdict<()>, NodeError> {
        step!(dependencies::check(database, received)?);
        step!(
            versions::validate(database, &self.tool, self.genesis(), &received.op)?
                .map_or_else(Verdict::Rejected, |()| Verdict::Ready)
        );
        Ok(Verdict::Ready)
    }
}

//! The steps every operation goes through, in order, before a tool sees it.
//! Each only reads: what they decide together is written once, as the
//! operation's status and, for a valid one, what is seen through it, here.

mod rules;
mod seen_ops;

use rusqlite::Connection;
use tool::{CausalPast, OpHash, RulesHash, Tool};

use super::queries::{self, BuiltOn, StoredOp};
use crate::{
    DatabaseError, Status, StoreError,
    held::{HeldOps, Verdict, validate_woken},
    topics, versions,
};
pub use seen_ops::SeenOps;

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
        let genesis = tool
            .genesis()
            .expect("a store is only made for a tool that is someone's");
        Ok(ByTheToolsRules {
            tool,
            rules_oldest_first: versions::store::rules_in_order(connection, genesis)?,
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
        step!(rules::find(self.tool, &self.rules_oldest_first, stored));
        let deps = queries::deps(connection, &stored.op.hash)?;
        let previous = queries::previous_in_log(connection, stored)?;
        let built_on: Vec<&Option<BuiltOn>> = previous
            .iter()
            .chain(deps.iter().map(|(_, built_on)| built_on))
            .collect();
        step!(Verdict::by_what_it_builds_on(built_on.iter().map(
            |built_on| built_on.as_ref().map(|built_on| built_on.status)
        )));
        Ok(rules::validate_dependencies(
            &self.rules_oldest_first,
            stored,
            &built_on,
        ))
    }

    /// What is seen through an operation its rules accept, seeing only what
    /// its author had: nothing for one they refuse. Asked once everything it
    /// builds on is valid.
    fn validate_by_its_rules(
        &self,
        connection: &Connection,
        topic_type: &str,
        stored: &StoredOp,
    ) -> Result<Option<CausalPast>, StoreError> {
        let seen = queries::seen_by_author_of(connection, stored)?;
        let seen_ops = SeenOps {
            connection,
            topic: &stored.topic,
            seen: &seen,
        };
        let accepted = self
            .tool
            .validate(topic_type, &stored.op, &seen_ops)
            .is_ok();
        Ok(accepted.then(|| seen.with(stored.op.author, stored.seq)))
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
        let seen_through_it = match self.validate_what_it_builds_on(connection, &stored)? {
            Verdict::Waiting => return Ok(None),
            Verdict::Rejected => None,
            Verdict::Ready => self.validate_by_its_rules(connection, &topic_type, &stored)?,
        };
        let status = match seen_through_it {
            Some(seen_through_it) => {
                queries::set_valid(connection, hash, &seen_through_it)?;
                Status::Valid
            }
            None => {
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

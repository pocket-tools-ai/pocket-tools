//! The steps every operation goes through, in order, before a tool sees it.
//! Each only reads: what they decide together is written once, as the
//! operation's status, here.

mod causal_past;
mod rules;

use rusqlite::Connection;
use tool::{OpHash, RulesHash, Tool};

use super::queries::{self, BuiltOn, StoredOp};
use crate::{
    DatabaseError, Status, StoreError,
    held::{HeldOps, Verdict, validate_woken},
    topics, versions,
};
pub use causal_past::CausalPast;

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

    /// An operation of the tool's own topics, step by step: first of all the
    /// rules that validate it, the ones it names, which the author may not
    /// have published yet as far as this device knows.
    fn validate(
        &self,
        connection: &Connection,
        topic_type: &str,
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
        step!(rules::validate_dependencies(
            &self.rules_oldest_first,
            stored,
            &built_on
        ));
        let deps: Vec<OpHash> = deps.iter().map(|(dep, _)| *dep).collect();
        let causal_past = CausalPast {
            connection,
            deps: &deps,
        };
        Ok(
            match self.tool.validate(topic_type, &stored.op, &causal_past) {
                Ok(()) => Verdict::Ready,
                Err(_) => Verdict::Rejected,
            },
        )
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
        let status = match self.validate(connection, &topic_type, &stored)? {
            Verdict::Waiting => return Ok(None),
            Verdict::Ready => Status::Valid,
            Verdict::Rejected => Status::Rejected,
        };
        queries::set_final_status(connection, hash, status)?;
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

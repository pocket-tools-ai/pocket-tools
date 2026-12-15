//! The steps every operation goes through, in order, before a tool sees it.
//! Each only reads: what they decide together is written once, as the
//! operation's status, here.

mod causal_past;
mod dependencies;
mod rules;

use rusqlite::Connection;
use tool::{OpHash, RulesHash, Tool};

use super::queries::{self, BuiltOn, StoredOp};
use crate::{DatabaseError, Status, StoreError, versions};
pub use causal_past::CausalPast;

// Why a step refused is not kept: nothing reads it, only the status.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The next step may look at it.
    Ready,
    /// Something it needs has not arrived or is not final yet.
    Waiting,
    Rejected,
}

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

    /// Pushes every unfinished operation as far as it can go, again and again
    /// while that lets others move: one becoming final can free those waiting
    /// on it. Gives those that became valid, in the order they did.
    pub(crate) fn validate_pending(
        &self,
        connection: &Connection,
    ) -> Result<Vec<StoredOp>, StoreError> {
        let mut became_valid = Vec::new();
        loop {
            let mut any_became_final = false;
            for hash in queries::unfinished(connection)? {
                let Some(stored) = self.validate_one(connection, &hash)? else {
                    continue;
                };
                any_became_final = true;
                if stored.status == Status::Valid {
                    became_valid.push(stored);
                }
            }
            if !any_became_final {
                return Ok(became_valid);
            }
        }
    }

    /// The operation with the final status it just got: accepted or
    /// refused. Nothing while it still waits for what it depends on. Its
    /// status is written here and nowhere else.
    fn validate_one(
        &self,
        connection: &Connection,
        hash: &OpHash,
    ) -> Result<Option<StoredOp>, StoreError> {
        let Some(stored) = queries::op(connection, hash)? else {
            return Ok(None);
        };
        if stored.status.is_final() {
            return Ok(None);
        }
        let Some(topic_type) = queries::topic_type(connection, &stored.topic)? else {
            return Ok(None);
        };
        let status = match self.validate(connection, &topic_type, &stored)? {
            Verdict::Waiting => return Ok(None),
            Verdict::Ready => Status::Valid,
            Verdict::Rejected => Status::Rejected,
        };
        queries::set_final_status(connection, hash, status)?;
        Ok(Some(StoredOp { status, ..stored }))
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
        step!(dependencies::validate(&built_on));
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

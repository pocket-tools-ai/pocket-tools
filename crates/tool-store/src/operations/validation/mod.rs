//! The steps every operation goes through, in order, before a tool sees it.
//! Each only reads: what they decide together is written once, as the
//! operation's status, here.

mod dependencies;
mod rules;

mod causal_past;

use rusqlite::Connection;
use tool::OpHash;

use super::{
    OperationsStore,
    queries::{self, StoredOp},
};
use crate::{Status, StoreError, versions};
pub use causal_past::CausalPast;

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

impl OperationsStore {
    /// Pushes every unfinished operation as far as it can go, again and again
    /// while that lets others move: one becoming final can free those waiting
    /// on it. Gives those
    /// that became valid, in the order they did.
    pub(super) fn validate_pending(
        &self,
        connection: &Connection,
    ) -> Result<Vec<StoredOp>, StoreError> {
        let mut became_valid = Vec::new();
        loop {
            let mut any_became_final = false;
            for hash in queries::unfinished(connection)? {
                let Some(status) = self.validate_one(connection, &hash)? else {
                    continue;
                };
                any_became_final = true;
                if status == Status::Valid {
                    became_valid.extend(queries::op(connection, &hash)?);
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
    fn validate_one(
        &self,
        connection: &Connection,
        hash: &OpHash,
    ) -> Result<Option<Status>, StoreError> {
        let Some(stored) = queries::op(connection, hash)? else {
            return Ok(None);
        };
        let Some(topic_type) = queries::topic_type(connection, &stored.topic)? else {
            return Ok(None);
        };
        let status = match self.validate_by_the_tools_rules(connection, &topic_type, &stored)? {
            Verdict::Waiting => return Ok(None),
            Verdict::Ready => Status::Valid,
            Verdict::Rejected(()) => Status::Rejected,
        };
        queries::set_status(connection, hash, status)?;
        Ok(Some(status))
    }

    /// An operation of the tool's own topics, step by step: first of all the
    /// rules that validate it, the ones it names, which the author may not
    /// have published yet as far as this device knows.
    fn validate_by_the_tools_rules(
        &self,
        connection: &Connection,
        topic_type: &str,
        stored: &StoredOp,
    ) -> Result<Verdict<()>, StoreError> {
        let in_order = versions::store::rules_in_order(connection, self.genesis())?;
        step!(rules::find(&self.tool, &in_order, stored));
        step!(dependencies::validate(connection, stored)?);
        step!(rules::validate_dependencies(connection, &in_order, stored)?);
        let causal_past = CausalPast {
            connection,
            deps: &stored.received.deps,
        };
        step!(
            self.tool
                .validate(topic_type, &stored.received.op, &causal_past)
                .map_or_else(Verdict::Rejected, |()| Verdict::Ready)
        );
        Ok(Verdict::Ready)
    }
}

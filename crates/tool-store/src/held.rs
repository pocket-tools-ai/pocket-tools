//! An operation is held until everything it builds on is valid, in the
//! versions topic as in the tool's own, and in the tool's own topics until
//! the operation its rules named has its final status. Nobody keeps a list
//! of who waits: what an operation builds on or waits for is in indexed
//! columns and rows, so whoever waits for one that just got its final
//! status is read from them, and only those are looked at again.

use std::collections::VecDeque;

use rusqlite::Connection;
use tool::OpHash;

use crate::{Status, StoreError};

/// What one step of validating decides about an operation.
// Why a step refused is not kept: nothing reads it, only the status.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The next step may look at it.
    Ready,
    /// Something it needs has not arrived or is not final yet.
    Waiting,
    Rejected,
}

impl Verdict {
    /// From the status of each operation one builds on, nothing for one
    /// that has not arrived. A rejected one wins over one still missing:
    /// nothing built on what was refused gets through, whatever else
    /// arrives, and nothing is validated before what it builds on has been.
    pub(crate) fn by_what_it_builds_on(
        statuses: impl IntoIterator<Item = Option<Status>>,
    ) -> Verdict {
        let mut verdict = Verdict::Ready;
        for status in statuses {
            match status {
                Some(Status::Rejected) => return Verdict::Rejected,
                Some(Status::Valid) => {}
                Some(Status::Received) | None => verdict = Verdict::Waiting,
            }
        }
        verdict
    }
}

/// The rules of one kind of topic, and where its operations are kept.
pub(crate) trait HeldOps {
    type Op;

    /// The operation with the final status it just got, which is written
    /// here and nowhere else. Nothing while it is still held, nor for one
    /// that already had its final status or that this device does not have.
    fn validate_if_not_held(
        &self,
        connection: &Connection,
        hash: &OpHash,
    ) -> Result<Option<(Self::Op, Status)>, StoreError>;

    /// In the order they arrived.
    fn building_on(
        &self,
        connection: &Connection,
        op: &Self::Op,
    ) -> Result<Vec<OpHash>, StoreError>;
}

/// Validates the `woken` operations that are no longer held, then whatever
/// builds on each one that got its final status, and so on. Gives those
/// that became valid, in the order they did.
pub(crate) fn validate_woken<Ops: HeldOps>(
    ops: &Ops,
    connection: &Connection,
    woken: Vec<OpHash>,
) -> Result<Vec<Ops::Op>, StoreError> {
    let mut woken = VecDeque::from(woken);
    let mut became_valid = Vec::new();
    while let Some(hash) = woken.pop_front() {
        let Some((op, status)) = ops.validate_if_not_held(connection, &hash)? else {
            continue;
        };
        woken.extend(ops.building_on(connection, &op)?);
        if status == Status::Valid {
            became_valid.push(op);
        }
    }
    Ok(became_valid)
}

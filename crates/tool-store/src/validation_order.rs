//! Nobody keeps a list of who waits: what an operation waits for is in indexed
//! columns, and is looked up when that gets its final status.

use std::collections::VecDeque;

use rusqlite::Connection;
use tool::OpHash;

use crate::{Status, StoreError};

// Why an operation was rejected is not kept: nothing reads it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Ready,
    Waiting,
    Rejected,
}

impl Verdict {
    /// `None` is an operation that has not arrived. A rejected one wins over it:
    /// nothing that arrives later can save what builds on it.
    pub(crate) fn from_dependencies(statuses: impl IntoIterator<Item = Option<Status>>) -> Verdict {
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

pub(crate) trait TopicValidator {
    type Op;

    /// None while it still waits, if it was already final, or if this device
    /// does not have it.
    fn validate_if_ready(
        &self,
        connection: &Connection,
        hash: &OpHash,
    ) -> Result<Option<(Self::Op, Status)>, StoreError>;

    fn dependents_of(
        &self,
        connection: &Connection,
        op: &Self::Op,
    ) -> Result<Vec<OpHash>, StoreError>;
}

pub(crate) fn validate_with_dependents<Validator: TopicValidator>(
    validator: &Validator,
    connection: &Connection,
    to_validate: Vec<OpHash>,
) -> Result<Vec<Validator::Op>, StoreError> {
    let mut to_validate = VecDeque::from(to_validate);
    let mut became_valid = Vec::new();
    while let Some(hash) = to_validate.pop_front() {
        let Some((op, status)) = validator.validate_if_ready(connection, &hash)? else {
            continue;
        };
        to_validate.extend(validator.dependents_of(connection, &op)?);
        if status == Status::Valid {
            became_valid.push(op);
        }
    }
    Ok(became_valid)
}

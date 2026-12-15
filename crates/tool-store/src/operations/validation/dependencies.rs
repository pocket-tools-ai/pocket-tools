use rusqlite::Connection;

use super::{
    Verdict,
    queries::{self, StoredOp},
};
use crate::{DatabaseError, Status};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error("its author's previous operation was rejected")]
    PredecessorRejected,
    #[error("it depends on {0}, which was rejected")]
    DependencyRejected(String),
}

/// Whether a received operation may go on. Nothing built on a rejected
/// operation gets through, and nothing is judged before what it builds on
/// has been.
pub fn validate(
    connection: &Connection,
    received: &StoredOp,
) -> Result<Verdict<Rejection>, DatabaseError> {
    let mut waiting = false;

    if received.seq > 0 {
        let predecessor = queries::status_in_log(
            connection,
            &received.topic,
            &received.op.author,
            received.seq - 1,
        )?;
        match predecessor {
            Some(Status::Rejected) => {
                return Ok(Verdict::Rejected(Rejection::PredecessorRejected));
            }
            Some(Status::Valid) => {}
            _ => waiting = true,
        }
    }

    for dependency in &received.op.deps {
        match queries::op(connection, dependency)?.map(|stored| stored.status) {
            Some(Status::Rejected) => {
                let rejection = Rejection::DependencyRejected(dependency.clone());
                return Ok(Verdict::Rejected(rejection));
            }
            Some(Status::Valid) => {}
            _ => waiting = true,
        }
    }

    Ok(if waiting {
        Verdict::Waiting
    } else {
        Verdict::Ready
    })
}

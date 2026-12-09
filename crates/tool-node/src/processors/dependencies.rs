use crate::{Database, DatabaseError, Status, StoredOp};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error("its author's previous operation was rejected")]
    PredecessorRejected,
    #[error("it depends on {0}, which was rejected")]
    DependencyRejected(String),
    #[error("it depends on {0}, which is in another topic")]
    DependencyElsewhere(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Everything it builds on is valid: the next processor may look at it.
    Ready,
    /// Something it builds on has not arrived or is not final yet.
    Waiting,
    Rejected(Rejection),
}

/// Decides whether a received operation may go on. Nothing built on a
/// rejected operation gets through, and nothing is judged before what it
/// builds on has been.
pub fn process(database: &Database, received: &StoredOp) -> Result<Verdict, DatabaseError> {
    let mut waiting = false;

    if received.seq > 0 {
        let predecessor =
            database.status_in_log(&received.topic, &received.op.author, received.seq - 1)?;
        match predecessor {
            Some(Status::Rejected) => {
                return reject(database, received, Rejection::PredecessorRejected);
            }
            Some(Status::Valid) => {}
            _ => waiting = true,
        }
    }

    for dependency in &received.op.deps {
        let stored = database.op(dependency)?;
        // An operation builds on the heads of its own topic. One elsewhere
        // would drag another topic into this one's causal past, and into
        // every snapshot of it.
        if stored
            .as_ref()
            .is_some_and(|stored| stored.topic != received.topic)
        {
            let rejection = Rejection::DependencyElsewhere(dependency.clone());
            return reject(database, received, rejection);
        }
        match stored.map(|stored| stored.status) {
            Some(Status::Rejected) => {
                let rejection = Rejection::DependencyRejected(dependency.clone());
                return reject(database, received, rejection);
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

fn reject(
    database: &Database,
    received: &StoredOp,
    rejection: Rejection,
) -> Result<Verdict, DatabaseError> {
    database.set_status(&received.op.hash, Status::Rejected)?;
    Ok(Verdict::Rejected(rejection))
}

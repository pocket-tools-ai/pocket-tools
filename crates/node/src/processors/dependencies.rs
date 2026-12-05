use crate::{Status, Store, StoreError, StoredOp};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error("its author's previous operation was rejected")]
    PredecessorRejected,
    #[error("it depends on {0}, which was rejected")]
    DependencyRejected(String),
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
pub fn process(store: &Store, network: &str, received: &StoredOp) -> Result<Verdict, StoreError> {
    let mut waiting = false;

    if received.seq > 0 {
        let predecessor =
            store.status_in_log(&received.topic, &received.op.author, received.seq - 1)?;
        match predecessor {
            Some(Status::Rejected) => {
                return reject(store, received, Rejection::PredecessorRejected);
            }
            Some(Status::Valid) => {}
            _ => waiting = true,
        }
    }

    for dependency in &received.op.deps {
        match store.op(network, dependency)?.map(|stored| stored.status) {
            Some(Status::Rejected) => {
                let rejection = Rejection::DependencyRejected(dependency.clone());
                return reject(store, received, rejection);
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

fn reject(store: &Store, received: &StoredOp, rejection: Rejection) -> Result<Verdict, StoreError> {
    store.set_status(&received.op.hash, Status::Rejected)?;
    Ok(Verdict::Rejected(rejection))
}

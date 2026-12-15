use super::{Verdict, queries::BuiltOn};
use crate::Status;

/// Whether a received operation may go on, by what this device has of each
/// operation it builds on: its author's previous one and those it depends
/// on. Nothing built on a rejected operation gets through, and nothing is
/// validated before what it builds on has been.
pub fn validate(built_on: &[&Option<BuiltOn>]) -> Verdict {
    let mut verdict = Verdict::Ready;
    for built_on in built_on {
        match built_on.as_ref().map(|built_on| built_on.status) {
            Some(Status::Rejected) => return Verdict::Rejected,
            Some(Status::Valid) => {}
            Some(Status::Received) | None => verdict = Verdict::Waiting,
        }
    }
    verdict
}

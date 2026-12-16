use rusqlite::Connection;

use super::{
    Verdict,
    queries::{self, BuiltOn, StoredOp},
};
use crate::DatabaseError;

/// Refuses an operation at a place in its author's log that holds another:
/// the author signed two there, and which one counts would otherwise
/// depend on which one a device got first. Whatever comes after them in
/// the log is refused with them.
pub fn validate_unforked(
    connection: &Connection,
    stored: &StoredOp,
) -> Result<Verdict, DatabaseError> {
    let here = queries::at_place_in_log(
        connection,
        &stored.topic,
        &stored.op.written.author,
        stored.seq,
    )?;
    Ok(if here.len() > 1 {
        Verdict::Rejected
    } else {
        Verdict::Ready
    })
}

/// Held until what is before it in its author's log has arrived and is
/// valid, refused if any of it was refused. Ready at once for the first of
/// a log.
pub fn by_the_previous(previous: Option<&[BuiltOn]>) -> Verdict {
    match previous {
        None => Verdict::Ready,
        Some([]) => Verdict::Waiting,
        Some(previous) => {
            Verdict::by_what_it_builds_on(previous.iter().map(|built_on| Some(built_on.status)))
        }
    }
}

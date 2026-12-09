use tool::TopicId;

use crate::{
    Database, DatabaseError, Status, StoredOp,
    migration::{MigrationGate, OriginRejection},
};

/// Refuses an operation that says it was carried over by a migration unless
/// the migration this device checked made exactly it.
pub fn process(
    database: &Database,
    gate: &MigrationGate,
    topic: &TopicId,
    received: &StoredOp,
) -> Result<Result<(), OriginRejection>, DatabaseError> {
    let outcome = gate.check(database, topic, &received.op);
    if outcome.is_err() {
        database.set_status(&received.op.hash, Status::Rejected)?;
    }
    Ok(outcome)
}

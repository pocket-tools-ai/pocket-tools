use tool::{SchemaRejection, Tool};

use crate::{Database, DatabaseError, Status, StoredOp};

/// Moves a received operation to schema-ok or rejected, by the schema of the
/// rules it was written under.
pub fn process(
    database: &Database,
    tool: &Tool,
    topic_type: &str,
    received: &StoredOp,
) -> Result<Result<(), SchemaRejection>, DatabaseError> {
    let outcome = tool.validate_schema_under(
        &received.op.rules,
        topic_type,
        &received.op.op_type,
        &received.op.payload,
    );
    let status = match outcome {
        Ok(()) => Status::SchemaOk,
        Err(_) => Status::Rejected,
    };
    database.set_status(&received.op.hash, status)?;
    Ok(outcome)
}

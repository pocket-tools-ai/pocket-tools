use schema::SchemaValidator;
use tool::{SchemaRejection, Tool};

use crate::{Database, DatabaseError, Status, StoredOp};

/// Moves a received operation to schema-ok or rejected.
pub fn process(
    database: &Database,
    tool: &Tool,
    schema_validator: &dyn SchemaValidator,
    topic_type: &str,
    received: &StoredOp,
) -> Result<Result<(), SchemaRejection>, DatabaseError> {
    let outcome = tool.validate_schema(
        topic_type,
        &received.op.op_type,
        &received.op.payload,
        schema_validator,
    );
    let status = match outcome {
        Ok(()) => Status::SchemaOk,
        Err(_) => Status::Rejected,
    };
    database.set_status(&received.op.hash, status)?;
    Ok(outcome)
}

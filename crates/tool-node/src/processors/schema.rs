use schema::{SchemaError, SchemaValidator};
use serde_json::Value;
use tool::{OpRules, OpType, OpTypeLookup, ToolFiles, UnknownOpType};

use crate::{Database, DatabaseError, Status, StoredOp};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error(transparent)]
    UnknownOpType(#[from] UnknownOpType),
    #[error("the payload does not fit the schema: {0}")]
    Schema(SchemaError),
}

/// Whether the payload has the shape its operation type declares.
pub fn check(
    tool: &ToolFiles,
    schema_validator: &dyn SchemaValidator,
    topic_type: &str,
    op_type: &str,
    payload: &Value,
) -> Result<(), Rejection> {
    let OpTypeLookup::DefinedByTool(OpType {
        rules: OpRules::DefinedByTool { schema, .. },
        ..
    }) = tool.op_type(topic_type, op_type)?
    else {
        return Ok(());
    };
    schema_validator
        .check(schema, payload)
        .map_err(Rejection::Schema)
}

/// Moves a received operation to schema-ok or rejected.
pub fn process(
    database: &Database,
    tool: &ToolFiles,
    schema_validator: &dyn SchemaValidator,
    topic_type: &str,
    received: &StoredOp,
) -> Result<Result<(), Rejection>, DatabaseError> {
    let outcome = check(
        tool,
        schema_validator,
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

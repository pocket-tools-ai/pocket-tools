use sandbox::{HostLookups, Limits, Sandbox, SandboxError};
use serde_json::{Map, Value, json};
use tool::{OpRules, OpType, OpTypeLookup, ToolFiles, UnknownOpType};

use super::CausalPast;
use crate::{Database, DatabaseError, Op, Status, StoredOp};

/// Every peer must reach the same verdict on the same operation, so these are
/// part of the protocol: changing them splits old and new app versions.
pub const LIMITS: Limits = Limits {
    steps: 2_000,
    memory_bytes: 32 * 1024 * 1024,
};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error(transparent)]
    UnknownOpType(#[from] UnknownOpType),
    #[error("validate returned {0} instead of true")]
    NotTrue(String),
    #[error("validate {0}")]
    Failed(SandboxError),
}

/// Whether the operation type's `validate` accepts the operation.
/// `causal_past` must only answer for operations `op` depends on, directly or
/// not: anything else would let two peers disagree.
pub fn check(
    tool: &ToolFiles,
    sandbox: &dyn Sandbox,
    topic_type: &str,
    op: &Op,
    causal_past: &dyn HostLookups,
) -> Result<(), Rejection> {
    let OpTypeLookup::DefinedByTool(OpType {
        rules: OpRules::DefinedByTool {
            validate_source, ..
        },
        ..
    }) = tool.op_type(topic_type, &op.op_type)?
    else {
        return Ok(());
    };
    let verdict = sandbox
        .call(
            validate_source,
            "validate",
            &json!(op),
            &Map::new(),
            causal_past,
            LIMITS,
        )
        .map_err(Rejection::Failed)?;
    if verdict == Value::Bool(true) {
        Ok(())
    } else {
        Err(Rejection::NotTrue(verdict.to_string()))
    }
}

/// Moves a schema-ok operation to valid or rejected.
pub fn process(
    database: &Database,
    tool: &ToolFiles,
    sandbox: &dyn Sandbox,
    network: &str,
    topic_type: &str,
    schema_ok: &StoredOp,
) -> Result<Result<(), Rejection>, DatabaseError> {
    let causal_past = CausalPast {
        database,
        network,
        deps: &schema_ok.op.deps,
    };
    let outcome = check(tool, sandbox, topic_type, &schema_ok.op, &causal_past);
    let status = match outcome {
        Ok(()) => Status::Valid,
        Err(_) => Status::Rejected,
    };
    database.set_status(&schema_ok.op.hash, status)?;
    Ok(outcome)
}

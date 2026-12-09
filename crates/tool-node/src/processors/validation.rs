use tool::{RulesRejection, Tool};

use super::CausalPast;
use crate::{Database, DatabaseError, Status, StoredOp};

/// Moves a schema-ok operation to valid or rejected.
pub fn process(
    database: &Database,
    tool: &Tool,
    topic_type: &str,
    schema_ok: &StoredOp,
) -> Result<Result<(), RulesRejection>, DatabaseError> {
    let causal_past = CausalPast {
        database,
        deps: &schema_ok.op.deps,
        topic_key: database.topic(&schema_ok.topic)?.map(|topic| topic.key),
    };
    let outcome = tool.validate_rules(topic_type, &schema_ok.op, &causal_past);
    let status = match outcome {
        Ok(()) => Status::Valid,
        Err(_) => Status::Rejected,
    };
    database.set_status(&schema_ok.op.hash, status)?;
    Ok(outcome)
}

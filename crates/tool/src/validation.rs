use sandbox::{HostLookups, Sandbox, SandboxError};
use schema::{SchemaError, SchemaValidator};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::{OpRules, OpType, OpTypeLookup, Tool, UnknownOpType};

/// tool-node serializes its operations through this, and tool-checks makes
/// operations up with it, so a rule sees the same shape in both.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct OpForRules<'a> {
    pub hash: &'a str,
    pub author: &'a str,
    pub timestamp: u64,
    #[serde(rename = "type")]
    pub op_type: &'a str,
    pub payload: &'a Value,
}

impl OpForRules<'_> {
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("strings, a number and a JSON value always serialize")
    }
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum SchemaRejection {
    #[error(transparent)]
    UnknownOpType(#[from] UnknownOpType),
    #[error("the payload does not fit the schema: {0}")]
    Schema(SchemaError),
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum RulesRejection {
    #[error(transparent)]
    UnknownOpType(#[from] UnknownOpType),
    #[error("validate returned {0} instead of true")]
    NotTrue(Value),
    #[error("validate {0}")]
    Failed(SandboxError),
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum ValidationError {
    #[error(transparent)]
    Schema(#[from] SchemaRejection),
    #[error(transparent)]
    Rules(#[from] RulesRejection),
}

impl Tool {
    /// The schema, then `validate`: what every node decides about `op`.
    /// `past` must only answer for operations `op` depends on, directly or
    /// not: anything else would let two peers disagree.
    pub fn validate(
        &self,
        topic_type: &str,
        op: OpForRules<'_>,
        schema_validator: &dyn SchemaValidator,
        sandbox: &dyn Sandbox,
        past: &dyn HostLookups,
    ) -> Result<(), ValidationError> {
        self.validate_schema(topic_type, op.op_type, op.payload, schema_validator)?;
        self.validate_rules(topic_type, op, sandbox, past)?;
        Ok(())
    }

    pub fn validate_schema(
        &self,
        topic_type: &str,
        op_type: &str,
        payload: &Value,
        schema_validator: &dyn SchemaValidator,
    ) -> Result<(), SchemaRejection> {
        let OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { schema, .. },
            ..
        }) = self.op_type(topic_type, op_type)?
        else {
            return Ok(());
        };
        schema_validator
            .check(schema, payload)
            .map_err(SchemaRejection::Schema)
    }

    /// Only exactly `true` from the operation type's `validate` accepts.
    pub fn validate_rules(
        &self,
        topic_type: &str,
        op: OpForRules<'_>,
        sandbox: &dyn Sandbox,
        past: &dyn HostLookups,
    ) -> Result<(), RulesRejection> {
        let OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool {
                validate_source, ..
            },
            ..
        }) = self.op_type(topic_type, op.op_type)?
        else {
            return Ok(());
        };
        let verdict = sandbox
            .call(
                validate_source,
                "validate",
                &op.to_value(),
                &Map::new(),
                past,
                sandbox::VALIDATE_LIMITS,
            )
            .map_err(RulesRejection::Failed)?;
        if verdict == Value::Bool(true) {
            Ok(())
        } else {
            Err(RulesRejection::NotTrue(verdict))
        }
    }

    pub fn validate_ephemeral(
        &self,
        topic_type: &str,
        message_type: &str,
        payload: &Value,
        schema_validator: &dyn SchemaValidator,
    ) -> Result<(), SchemaRejection> {
        let schema = self.ephemeral_schema(topic_type, message_type)?;
        schema_validator
            .check(schema, payload)
            .map_err(SchemaRejection::Schema)
    }
}

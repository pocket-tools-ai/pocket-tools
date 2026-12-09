use serde_json::{Map, Value, json};

use crate::{
    Op, OpRules, OpType, OpTypeLookup, Tool, UnknownOpType,
    sandbox::{SandboxError, TopicContext, VALIDATE_LIMITS},
    schema::SchemaMismatch,
};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum SchemaRejection {
    #[error(transparent)]
    UnknownOpType(#[from] UnknownOpType),
    #[error("the payload does not fit the schema: {0}")]
    Schema(SchemaMismatch),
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
    /// `context` must only answer for operations `op` depends on, directly or
    /// not: anything else would let two peers disagree.
    pub fn validate(
        &self,
        topic_type: &str,
        op: &Op,
        context: &dyn TopicContext,
    ) -> Result<(), ValidationError> {
        self.validate_schema(topic_type, &op.op_type, &op.payload)?;
        self.validate_rules(topic_type, op, context)?;
        Ok(())
    }

    pub fn validate_schema(
        &self,
        topic_type: &str,
        op_type: &str,
        payload: &Value,
    ) -> Result<(), SchemaRejection> {
        let OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { schema, .. },
            ..
        }) = self.op_type(topic_type, op_type)?
        else {
            return Ok(());
        };
        schema.check(payload).map_err(SchemaRejection::Schema)
    }

    /// Only exactly `true` from the operation type's `validate` accepts.
    pub fn validate_rules(
        &self,
        topic_type: &str,
        op: &Op,
        context: &dyn TopicContext,
    ) -> Result<(), RulesRejection> {
        let OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { validate, .. },
            ..
        }) = self.op_type(topic_type, &op.op_type)?
        else {
            return Ok(());
        };
        let mut ctx_values = Map::new();
        if let Some(topic_key) = context.topic_key() {
            ctx_values.insert("topicKey".to_string(), Value::String(topic_key));
        }
        // A migrated operation is judged as written by whoever wrote it in the
        // older network; that it was carried over honestly is checked apart.
        let mut judged = json!(op);
        judged["author"] = Value::String(op.effective_author().to_string());
        let verdict = validate
            .call("validate", &judged, &ctx_values, context, VALIDATE_LIMITS)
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
    ) -> Result<(), SchemaRejection> {
        self.ephemeral_schema(topic_type, message_type)?
            .check(payload)
            .map_err(SchemaRejection::Schema)
    }
}

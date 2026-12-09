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
        self.validate_schema_under(&op.rules, topic_type, &op.op_type, &op.payload)?;
        self.validate_rules(topic_type, op, context)?;
        Ok(())
    }

    /// Against the schema of today's rules.
    pub fn validate_schema(
        &self,
        topic_type: &str,
        op_type: &str,
        payload: &Value,
    ) -> Result<(), SchemaRejection> {
        self.validate_schema_under("", topic_type, op_type, payload)
    }

    /// Against the schema of the rules with this hash: an operation is judged
    /// by the rules it was written under, today's or earlier ones.
    pub fn validate_schema_under(
        &self,
        rules: &str,
        topic_type: &str,
        op_type: &str,
        payload: &Value,
    ) -> Result<(), SchemaRejection> {
        let OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { schema, .. },
            ..
        }) = self.op_type_under(rules, topic_type, op_type)?
        else {
            return Ok(());
        };
        schema.check(payload).map_err(SchemaRejection::Schema)
    }

    /// Only exactly `true` from the operation type's `validate` accepts: the
    /// one of the rules `op` was written under.
    pub fn validate_rules(
        &self,
        topic_type: &str,
        op: &Op,
        context: &dyn TopicContext,
    ) -> Result<(), RulesRejection> {
        let OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { validate, .. },
            ..
        }) = self.op_type_under(&op.rules, topic_type, &op.op_type)?
        else {
            return Ok(());
        };
        let verdict = validate
            .call(
                "validate",
                &json!(op),
                &Map::new(),
                context,
                VALIDATE_LIMITS,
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
    ) -> Result<(), SchemaRejection> {
        self.validate_ephemeral_under("", topic_type, message_type, payload)
    }

    /// A short-lived message against the rules with this hash.
    pub fn validate_ephemeral_under(
        &self,
        rules: &str,
        topic_type: &str,
        message_type: &str,
        payload: &Value,
    ) -> Result<(), SchemaRejection> {
        self.ephemeral_schema_under(rules, topic_type, message_type)?
            .check(payload)
            .map_err(SchemaRejection::Schema)
    }
}

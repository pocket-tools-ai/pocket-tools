use std::{fmt, sync::Arc};

use serde_json::Value;

/// What a payload broke in its schema.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("{0}")]
pub struct SchemaMismatch(pub String);

/// A JSON Schema of the tool, compiled once.
#[derive(Clone)]
pub struct Schema {
    json: Value,
    validator: Arc<jsonschema::Validator>,
}

impl Schema {
    /// The schema, once it is known to be a valid JSON Schema; otherwise why
    /// not.
    pub(crate) fn compile(json: Value) -> Result<Self, String> {
        let validator = jsonschema::validator_for(&json).map_err(|error| error.to_string())?;
        Ok(Schema {
            json,
            validator: Arc::new(validator),
        })
    }

    pub fn json(&self) -> &Value {
        &self.json
    }

    pub fn check(&self, instance: &Value) -> Result<(), SchemaMismatch> {
        self.validator
            .validate(instance)
            .map_err(|error| SchemaMismatch(error.to_string()))
    }

    /// As `check`, saying where it does not fit but not what is there, for
    /// what whoever hears of it may not read.
    pub(crate) fn check_without_revealing_values(
        &self,
        instance: &Value,
    ) -> Result<(), SchemaMismatch> {
        self.validator.validate(instance).map_err(|error| {
            SchemaMismatch(format!("{}: {}", error.instance_path(), error.masked()))
        })
    }
}

impl PartialEq for Schema {
    fn eq(&self, other: &Self) -> bool {
        self.json == other.json
    }
}

impl fmt::Debug for Schema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Schema").field(&self.json).finish()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_instance_that_matches_passes() {
        let schema = Schema::compile(json!({ "type": "object", "required": ["word"] })).unwrap();
        assert_eq!(schema.check(&json!({ "word": "poma" })), Ok(()));
    }

    #[test]
    fn an_instance_that_does_not_match_is_a_mismatch() {
        let schema = Schema::compile(json!({ "type": "object", "required": ["word"] })).unwrap();
        assert!(schema.check(&json!({})).is_err());
    }

    #[test]
    fn a_broken_schema_does_not_compile() {
        assert!(Schema::compile(json!({ "type": "no-such-type" })).is_err());
    }
}

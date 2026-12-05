use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use serde_json::Value;

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum SchemaError {
    #[error("the schema itself is not valid: {0}")]
    InvalidSchema(String),
    #[error("{0}")]
    Mismatch(String),
}

pub trait SchemaValidator {
    fn check(&self, schema: &Value, instance: &Value) -> Result<(), SchemaError>;
}

/// Parses each schema once and reuses it, since the same few schemas check
/// every operation of a tool.
#[derive(Default)]
pub struct JsonSchemaValidator {
    validators_by_schema: Mutex<HashMap<String, Arc<jsonschema::Validator>>>,
}

impl JsonSchemaValidator {
    fn validator(&self, schema: &Value) -> Result<Arc<jsonschema::Validator>, SchemaError> {
        let schema_text = schema.to_string();
        let mut validators = self
            .validators_by_schema
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(validator) = validators.get(&schema_text) {
            return Ok(validator.clone());
        }
        let validator = jsonschema::validator_for(schema)
            .map(Arc::new)
            .map_err(|error| SchemaError::InvalidSchema(error.to_string()))?;
        validators.insert(schema_text, validator.clone());
        Ok(validator)
    }
}

impl SchemaValidator for JsonSchemaValidator {
    fn check(&self, schema: &Value, instance: &Value) -> Result<(), SchemaError> {
        self.validator(schema)?
            .validate(instance)
            .map_err(|error| SchemaError::Mismatch(error.to_string()))
    }
}

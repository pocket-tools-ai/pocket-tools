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

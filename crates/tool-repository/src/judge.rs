use std::collections::HashMap;

use sandbox::{HostLookups, Sandbox, SandboxError};
use schema::{SchemaError, SchemaValidator};
use serde_json::{Map, Value, json};

/// Operations accepted so far in one topic, in the order they were written,
/// standing in for the causal past the app gives `validate`.
#[derive(Default)]
pub(crate) struct Accepted {
    ops: Vec<Value>,
    index_by_hash: HashMap<String, usize>,
}

impl Accepted {
    pub fn push(&mut self, op: Value) {
        let hash = op["hash"].as_str().unwrap_or_default().to_string();
        self.index_by_hash.insert(hash, self.ops.len());
        self.ops.push(op);
    }

    pub fn all(&self) -> &[Value] {
        &self.ops
    }
}

impl HostLookups for Accepted {
    fn get(&self, hash: &str) -> Option<Value> {
        self.index_by_hash
            .get(hash)
            .map(|index| self.ops[*index].clone())
    }

    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value> {
        let Some(&newest) = self.index_by_hash.get(hash) else {
            return Vec::new();
        };
        let author = &self.ops[newest]["author"];
        let log: Vec<Value> = self.ops[..=newest]
            .iter()
            .filter(|op| &op["author"] == author)
            .cloned()
            .collect();
        log[log.len().saturating_sub(max_ops)..].to_vec()
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Refusal {
    Schema(String),
    NotTrue(Value),
    Failed(SandboxError),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Schema(reason) => write!(f, "the payload does not match the schema: {reason}"),
            Refusal::NotTrue(verdict) => write!(f, "validate.js returned {verdict}"),
            Refusal::Failed(error) => write!(f, "validate.js {error}"),
        }
    }
}

pub(crate) fn op(
    hash: &str,
    author: &str,
    timestamp: u64,
    op_type: &str,
    payload: &Value,
) -> Value {
    json!({
        "hash": hash,
        "author": author,
        "timestamp": timestamp,
        "type": op_type,
        "payload": payload,
    })
}

/// What the app would decide about `op`: its schema, then its `validate`,
/// under the same limits.
pub(crate) fn judge(
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
    schema: &Value,
    validate_source: &str,
    op: &Value,
    accepted: &Accepted,
) -> Result<(), Refusal> {
    if let Err(SchemaError::Mismatch(reason) | SchemaError::InvalidSchema(reason)) =
        validator.check(schema, &op["payload"])
    {
        return Err(Refusal::Schema(reason));
    }
    run_validate(sandbox, validate_source, op, accepted)
}

pub(crate) fn run_validate(
    sandbox: &dyn Sandbox,
    validate_source: &str,
    op: &Value,
    accepted: &Accepted,
) -> Result<(), Refusal> {
    let verdict = sandbox
        .call(
            validate_source,
            "validate",
            op,
            &Map::new(),
            accepted,
            sandbox::VALIDATE_LIMITS,
        )
        .map_err(Refusal::Failed)?;
    if verdict == Value::Bool(true) {
        Ok(())
    } else {
        Err(Refusal::NotTrue(verdict))
    }
}

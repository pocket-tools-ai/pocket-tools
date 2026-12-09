//! Carrying data over when a new version of a tool changes its rules, and so
//! its network. The new version's `migrate.js` turns each operation of the
//! old network into what it becomes in the new one. Every peer runs it over
//! the same operations in the same order, so all of them can check what the
//! owner carried over.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{
    Op, Origin, Tool,
    sandbox::{Limits, NoContext, SandboxError},
};

pub const MIGRATE_FILE: &str = "migrate.js";

/// Per operation migrated. Part of the protocol, like `VALIDATE_LIMITS`:
/// every peer must reach the same result.
pub const MIGRATE_LIMITS: Limits = Limits {
    steps: 10_000,
    memory_bytes: 32 * 1024 * 1024,
};

/// What one old operation may become, at most.
const MAX_OPS_PER_OP: usize = 16;
/// What a whole migration may read and produce, so a snapshot can't keep
/// phones busy for long or fill them.
pub const MAX_MIGRATED_OPS: usize = 20_000;

/// A public topic of a tool, by its type and key.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TopicRef {
    #[serde(rename = "type")]
    pub topic_type: String,
    pub key: String,
}

/// One old operation and the topic it was in.
pub struct MigrationInput {
    pub topic: TopicRef,
    pub op: Op,
}

/// An operation of the new network that `migrate.js` made out of an old one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MigratedOp {
    pub topic: TopicRef,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    pub origin: Origin,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum MigrationError {
    #[error("this version has no {MIGRATE_FILE}")]
    NoMigrateScript,
    #[error("the migration reads or makes more than {MAX_MIGRATED_OPS} operations")]
    TooMany,
}

/// Why one operation was left behind: every peer drops the same ones, so
/// nobody can block a migration by writing an operation `migrate.js` chokes
/// on.
#[derive(Debug, PartialEq, Eq)]
pub enum Dropped {
    Failed(SandboxError),
    NotAnOperation(String),
    TooMany,
    /// An operation stays in the topic it was written in: a migration may
    /// reshape what someone wrote, never move it to say something elsewhere.
    OtherTopic,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Returned {
    #[serde(rename = "type")]
    op_type: String,
    #[serde(default)]
    payload: Value,
    topic: Option<TopicRef>,
}

impl Tool {
    /// What the old operations become in this version, in order. Each is
    /// handed to `migrate(op, ctx)` with `ctx.topic` set to where it was; it
    /// returns null, one operation or a list of them, each `{ type, payload }`
    /// in the same topic. One it fails on, or returns something else for,
    /// is left behind.
    pub fn migrate_ops(
        &self,
        inputs: &[MigrationInput],
    ) -> Result<Vec<MigratedOp>, MigrationError> {
        let script = self
            .migrate
            .as_ref()
            .ok_or(MigrationError::NoMigrateScript)?;
        if inputs.len() > MAX_MIGRATED_OPS {
            return Err(MigrationError::TooMany);
        }
        let mut migrated = Vec::new();
        for input in inputs {
            match self.migrate_one(script, input) {
                Ok(made) => migrated.extend(made),
                // The same on every peer: left behind, like an operation that
                // came after the snapshot.
                Err(_dropped) => continue,
            }
            if migrated.len() > MAX_MIGRATED_OPS {
                return Err(MigrationError::TooMany);
            }
        }
        Ok(migrated)
    }

    fn migrate_one(
        &self,
        script: &crate::Script,
        input: &MigrationInput,
    ) -> Result<Vec<MigratedOp>, Dropped> {
        let mut ctx_values = Map::new();
        ctx_values.insert("topic".to_string(), json!(input.topic));
        let returned = script
            .call(
                "migrate",
                &input.op.for_rules(),
                &ctx_values,
                &NoContext,
                MIGRATE_LIMITS,
            )
            .map_err(Dropped::Failed)?;
        let returned = match returned {
            Value::Null => Vec::new(),
            Value::Array(list) => list,
            one => vec![one],
        };
        if returned.len() > MAX_OPS_PER_OP {
            return Err(Dropped::TooMany);
        }
        // An operation migrated before keeps pointing at where it was first
        // written.
        let origin = input.op.origin.clone().unwrap_or_else(|| Origin {
            author: input.op.author.clone(),
            hash: input.op.hash.clone(),
        });
        let public = self
            .topic_types
            .get(&input.topic.topic_type)
            .is_some_and(|topic_type| !topic_type.private);
        if !public {
            return Err(Dropped::OtherTopic);
        }
        returned
            .into_iter()
            .map(|value| {
                let shown = value.to_string();
                let returned: Returned = serde_json::from_value(value)
                    .map_err(|error| Dropped::NotAnOperation(format!("{shown}: {error}")))?;
                if returned.topic.is_some_and(|topic| topic != input.topic) {
                    return Err(Dropped::OtherTopic);
                }
                Ok(MigratedOp {
                    topic: input.topic.clone(),
                    op_type: returned.op_type,
                    payload: returned.payload,
                    origin: origin.clone(),
                })
            })
            .collect()
    }
}

/// What a version promises its migration makes: the hash of every migrated
/// operation, in order.
pub fn migration_checksum(migrated: &[MigratedOp]) -> String {
    let mut hasher = blake3::Hasher::new();
    for op in migrated {
        let encoded = serde_json::to_vec(op).expect("plain JSON values always encode");
        hasher.update(&(encoded.len() as u64).to_le_bytes());
        hasher.update(&encoded);
    }
    hasher.finalize().to_hex().to_string()
}

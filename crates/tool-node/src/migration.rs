//! What a network accepts as carried over from an older version's network.
//!
//! Only the tool's owner may publish an operation with an origin, and only
//! one this device worked out itself by running the migration over the old
//! network: otherwise the owner could put words in anyone's mouth. The
//! device writes what it worked out next to the network's databases before
//! the network first opens, and every later start reads it back.

use std::{collections::HashMap, fs, io, path::Path};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{MigratedOp, Op, Origin, Tool, TopicId, UnknownOpType};

pub const MIGRATION_CHECK_FILE: &str = "migration.json";

/// One operation the migration makes, as it must arrive.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedOp {
    pub topic: TopicId,
    pub op_type: String,
    /// The payload with its object keys sorted, so the same value always
    /// reads the same however it was encoded on the way.
    pub payload: String,
    pub origin: Origin,
}

/// Who ran the migration and what it made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MigrationCheck {
    pub owner: String,
    pub expected: Vec<ExpectedOp>,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum OriginRejection {
    #[error("it says it was carried over from an older version, but this network had no migration")]
    NoMigration,
    #[error("only the tool's owner may carry operations over")]
    NotTheOwner,
    #[error("it is not one of the operations the migration makes")]
    NotMigrated,
    #[error("the migration makes it fewer times than it arrived")]
    AlreadyCarriedOver,
}

impl MigrationCheck {
    /// `tool` is the new version, already given its tool key.
    pub fn new(owner: &str, tool: &Tool, migrated: &[MigratedOp]) -> Result<Self, UnknownOpType> {
        let expected = migrated
            .iter()
            .map(|op| {
                Ok(ExpectedOp {
                    topic: tool.topic_id(&op.topic.topic_type, &op.topic.key)?,
                    op_type: op.op_type.clone(),
                    payload: canonical(&op.payload),
                    origin: op.origin.clone(),
                })
            })
            .collect::<Result<_, UnknownOpType>>()?;
        Ok(MigrationCheck {
            owner: owner.to_string(),
            expected,
        })
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let json = serde_json::to_vec(self).map_err(io::Error::other)?;
        // Written whole or not at all: a half-written file must never open
        // the network to anything.
        let partial = dir.join(format!("{MIGRATION_CHECK_FILE}.partial"));
        fs::write(&partial, json)?;
        fs::rename(partial, dir.join(MIGRATION_CHECK_FILE))
    }

    pub fn load(dir: &Path) -> io::Result<Option<Self>> {
        match fs::read(dir.join(MIGRATION_CHECK_FILE)) {
            Ok(json) => Ok(Some(
                serde_json::from_slice(&json).map_err(io::Error::other)?,
            )),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// A migration check, ready to answer quickly: how many times the
/// migration makes each operation.
#[derive(Clone, Debug, Default)]
pub struct MigrationGate {
    owner: Option<String>,
    expected: HashMap<ExpectedOp, usize>,
}

impl From<MigrationCheck> for MigrationGate {
    fn from(check: MigrationCheck) -> Self {
        let mut expected = HashMap::new();
        for op in check.expected {
            *expected.entry(op).or_default() += 1;
        }
        MigrationGate {
            owner: Some(check.owner),
            expected,
        }
    }
}

impl MigrationGate {
    /// Whether an operation may say where it was carried over from, given
    /// what the topic already holds: each one the migration makes is accepted
    /// as many times as it makes it, so none can be replayed. Those that
    /// don't say are none of its business.
    pub fn check(
        &self,
        database: &crate::Database,
        topic: &TopicId,
        op: &Op,
    ) -> Result<(), OriginRejection> {
        self.check_alone(topic, op)?;
        let Some(origin) = &op.origin else {
            return Ok(());
        };
        let payload = canonical(&op.payload);
        let earlier = database
            .carried_over_from(topic, origin, &op.hash)
            .map_err(|_| OriginRejection::NotMigrated)?
            .into_iter()
            .filter(|(op_type, earlier)| op_type == &op.op_type && canonical(earlier) == payload)
            .count();
        let arrived = ExpectedOp {
            topic: *topic,
            op_type: op.op_type.clone(),
            payload,
            origin: origin.clone(),
        };
        if earlier < self.expected.get(&arrived).copied().unwrap_or(0) {
            Ok(())
        } else {
            Err(OriginRejection::AlreadyCarriedOver)
        }
    }

    fn check_alone(&self, topic: &TopicId, op: &Op) -> Result<(), OriginRejection> {
        let Some(origin) = &op.origin else {
            return Ok(());
        };
        let owner = self.owner.as_ref().ok_or(OriginRejection::NoMigration)?;
        if &op.author != owner {
            return Err(OriginRejection::NotTheOwner);
        }
        let arrived = ExpectedOp {
            topic: *topic,
            op_type: op.op_type.clone(),
            payload: canonical(&op.payload),
            origin: origin.clone(),
        };
        if self.expected.contains_key(&arrived) {
            Ok(())
        } else {
            Err(OriginRejection::NotMigrated)
        }
    }
}

/// JSON with every object's keys sorted.
pub fn canonical(value: &Value) -> String {
    fn sorted(value: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort();
                let mut out = serde_json::Map::new();
                for key in keys {
                    out.insert(key.clone(), sorted(&map[key]));
                }
                Value::Object(out)
            }
            Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
            other => other.clone(),
        }
    }
    // With serde_json's sorted maps this is the plain encoding; with
    // insertion-ordered ones, re-inserting in sorted order makes it so.
    sorted(value).to_string()
}

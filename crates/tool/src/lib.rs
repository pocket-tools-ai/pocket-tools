mod bundle;
mod compile;
mod error;
mod layout;
mod notification;
mod op;
mod playground;
mod problems;
mod sandbox;
mod scenarios;
mod schema;
mod topic_id;
mod validation;

use std::collections::BTreeMap;

pub use bundle::{ListedFile, ToolBundle};
pub use error::{BundleError, ToolError};
pub use notification::{BlobIcon, Conversation, LargeIcon, LetterTile, Notification, NotifyError};
pub use op::Op;
pub use playground::Playground;
pub use problems::{Problem, ProblemKind};
pub use sandbox::{Limits, NoContext, SandboxError, Script, TopicContext, VALIDATE_LIMITS};
pub use scenarios::SCENARIOS_FILE;
pub use schema::{Schema, SchemaMismatch};
use serde::{Deserialize, Serialize};
pub use topic_id::{NotATopicId, TopicId};
pub use validation::{RulesRejection, SchemaRejection, ValidationError};

/// Group changes come from p2panda's own group rules, so a tool can react to
/// them (notify) but cannot define what they look like or when they are valid.
pub const GROUP_OP_TYPES: [&str; 5] = [
    "create-group",
    "add-member",
    "remove-member",
    "promote",
    "demote",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TopicType {
    pub private: bool,
    pub op_types: BTreeMap<String, OpType>,
    /// The JSON Schema of each kind of short-lived message, which reaches only
    /// whoever has the tool open and is never stored.
    pub ephemeral_schemas: BTreeMap<String, Schema>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpType {
    pub rules: OpRules,
    pub notify: Option<Script>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OpRules {
    DefinedByTool { schema: Schema, validate: Script },
    GroupManagement,
}

/// What a tool's files mean, read once: its manifest, the rules of its topics
/// and the files its interface is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub manifest: Manifest,
    pub topic_types: BTreeMap<String, TopicType>,
    network_id: blake3::Hash,
    files: BTreeMap<String, Vec<u8>>,
}

pub enum OpTypeLookup<'a> {
    DefinedByTool(&'a OpType),
    /// p2panda's group rules already decided these are valid; the tool may
    /// still have declared a notify function for them.
    GroupManagement(Option<&'a OpType>),
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum UnknownOpType {
    #[error("this tool has no topic type {0}")]
    TopicType(String),
    #[error("topic type {topic_type} has no operation type {op_type}")]
    OpType { topic_type: String, op_type: String },
    #[error("topic type {topic_type} has no short-lived message type {message_type}")]
    EphemeralType {
        topic_type: String,
        message_type: String,
    },
}

/// Length prefixes keep ("ab", "c") and ("a", "bc") apart.
fn topic_id(network: &str, topic_type: &str, key: &str) -> TopicId {
    let mut hasher = blake3::Hasher::new();
    for part in [network, topic_type, key] {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().into()
}

impl Tool {
    /// The same tool, topic type and key give the same topic on every device,
    /// so people find each other's data without being told where it is. `key`
    /// is empty for the one topic of that type the whole tool shares.
    pub fn topic_id(&self, topic_type: &str, key: &str) -> Result<TopicId, UnknownOpType> {
        if !self.topic_types.contains_key(topic_type) {
            return Err(UnknownOpType::TopicType(topic_type.to_string()));
        }
        Ok(topic_id(&self.network_id.to_hex(), topic_type, key))
    }

    pub fn op_type(
        &self,
        topic_type: &str,
        op_type: &str,
    ) -> Result<OpTypeLookup<'_>, UnknownOpType> {
        let topic = self
            .topic_types
            .get(topic_type)
            .ok_or_else(|| UnknownOpType::TopicType(topic_type.to_string()))?;
        let declared = topic.op_types.get(op_type);
        if topic.private && GROUP_OP_TYPES.contains(&op_type) {
            return Ok(OpTypeLookup::GroupManagement(declared));
        }
        declared
            .map(OpTypeLookup::DefinedByTool)
            .ok_or_else(|| UnknownOpType::OpType {
                topic_type: topic_type.to_string(),
                op_type: op_type.to_string(),
            })
    }

    pub fn ephemeral_schema(
        &self,
        topic_type: &str,
        message_type: &str,
    ) -> Result<&Schema, UnknownOpType> {
        let topic = self
            .topic_types
            .get(topic_type)
            .ok_or_else(|| UnknownOpType::TopicType(topic_type.to_string()))?;
        topic
            .ephemeral_schemas
            .get(message_type)
            .ok_or_else(|| UnknownOpType::EphemeralType {
                topic_type: topic_type.to_string(),
                message_type: message_type.to_string(),
            })
    }

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// Tools with the same rules share a network, and with it their data.
    pub fn network_id(&self) -> blake3::Hash {
        self.network_id
    }

    pub fn bundle(&self) -> ToolBundle {
        ToolBundle::new(self.files.clone()).expect("its paths were checked as a bundle")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_type_is_part_of_the_topic() {
        assert_ne!(
            topic_id("network", "items", "a"),
            topic_id("network", "games", "a")
        );
        assert_ne!(
            topic_id("network", "item", "sa"),
            topic_id("network", "items", "a")
        );
        assert_ne!(
            topic_id("network", "items", ""),
            topic_id("other network", "items", "")
        );
    }
}

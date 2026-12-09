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
pub use layout::HISTORY_DIR;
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
    /// Who made the tool: the public key, in hex, of the device that did.
    /// Only the author publishes its versions. A bundle without one is not
    /// yet anyone's tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Only in the bundle the tool began as: tells apart two tools the same
    /// author makes from the same files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
    /// Only in later versions: the hash of the bundle the tool began as,
    /// which can't say its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_bundle_hash: Option<String>,
}

/// Names a tool everywhere, whatever its version: its author and the bundle
/// it began as. Two different tools can't share one, since they would have
/// begun as the same bundle.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ToolIdentity {
    pub author: String,
    /// The hash of the zip of the tool's first version.
    pub original_bundle_hash: String,
}

impl ToolIdentity {
    /// The network the tool's data lives in, the same for every version.
    pub fn network_id(&self) -> blake3::Hash {
        let mut hasher = blake3::Hasher::new();
        for part in ["tool network", &self.author, &self.original_bundle_hash] {
            hasher.update(&(part.len() as u64).to_le_bytes());
            hasher.update(part.as_bytes());
        }
        hasher.finalize()
    }
}

/// The topic every tool has for its own versions, which no tool can declare:
/// its name is not one a topic type can have.
pub const VERSIONS_TOPIC_TYPE: &str = "$versions";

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
    /// Today's rules.
    pub topic_types: BTreeMap<String, TopicType>,
    /// The earlier rules the bundle carries in `history/`, by the hash of
    /// their files: what was written under them is still judged by them.
    history: BTreeMap<String, BTreeMap<String, TopicType>>,
    rules_hash: blake3::Hash,
    identity: Option<ToolIdentity>,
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
    #[error("this tool does not carry the rules {0}")]
    Rules(String),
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
    /// is empty for the one topic of that type the whole tool shares. A type
    /// only earlier rules had still names its topics.
    pub fn topic_id(&self, topic_type: &str, key: &str) -> Result<TopicId, UnknownOpType> {
        if self.is_private(topic_type).is_none() {
            return Err(UnknownOpType::TopicType(topic_type.to_string()));
        }
        Ok(topic_id(&self.network_id.to_hex(), topic_type, key))
    }

    /// The topic where the tool's author publishes its versions.
    pub fn versions_topic_id(&self) -> TopicId {
        topic_id(&self.network_id.to_hex(), VERSIONS_TOPIC_TYPE, "")
    }

    /// Whether topics of this type are private, by today's rules or the
    /// latest earlier ones that had it; `None` if none ever did. It can't
    /// differ between them.
    pub fn is_private(&self, topic_type: &str) -> Option<bool> {
        self.topic_types
            .get(topic_type)
            .or_else(|| {
                self.history
                    .values()
                    .find_map(|rules| rules.get(topic_type))
            })
            .map(|topic_type| topic_type.private)
    }

    /// Whose tool this is and which one, if it is someone's yet.
    pub fn identity(&self) -> Option<ToolIdentity> {
        self.identity.clone()
    }

    /// The hash of today's rules files.
    pub fn rules_hash(&self) -> blake3::Hash {
        self.rules_hash
    }

    /// The rules with this hash, in hex: today's, or earlier ones the bundle
    /// carries. The empty hash stands for today's.
    pub fn rules(&self, rules: &str) -> Option<&BTreeMap<String, TopicType>> {
        if rules.is_empty() || rules == self.rules_hash.to_hex().as_str() {
            return Some(&self.topic_types);
        }
        self.history.get(rules)
    }

    /// The hashes of the earlier rules the bundle carries.
    pub fn earlier_rules(&self) -> impl Iterator<Item = &str> {
        self.history.keys().map(String::as_str)
    }

    pub fn op_type(
        &self,
        topic_type: &str,
        op_type: &str,
    ) -> Result<OpTypeLookup<'_>, UnknownOpType> {
        self.op_type_under("", topic_type, op_type)
    }

    /// The operation type as the rules with this hash define it.
    pub fn op_type_under(
        &self,
        rules: &str,
        topic_type: &str,
        op_type: &str,
    ) -> Result<OpTypeLookup<'_>, UnknownOpType> {
        let topic = self
            .rules(rules)
            .ok_or_else(|| UnknownOpType::Rules(rules.to_string()))?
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
        self.ephemeral_schema_under("", topic_type, message_type)
    }

    pub fn ephemeral_schema_under(
        &self,
        rules: &str,
        topic_type: &str,
        message_type: &str,
    ) -> Result<&Schema, UnknownOpType> {
        let topic = self
            .rules(rules)
            .ok_or_else(|| UnknownOpType::Rules(rules.to_string()))?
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

    /// The network the tool's data lives in: its identity's, the same for
    /// every version. A bundle that is nobody's tool yet stands alone in the
    /// network of its rules.
    pub fn network_id(&self) -> blake3::Hash {
        self.network_id
    }

    /// Whether this version carries every rule set `earlier` does: nothing
    /// written under the rules a device has would lose its rules by moving
    /// to this version.
    pub fn carries_rules_of(&self, earlier: &Tool) -> bool {
        earlier
            .earlier_rules()
            .chain([earlier.rules_hash.to_hex().as_str()])
            .all(|rules| self.rules(rules).is_some())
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

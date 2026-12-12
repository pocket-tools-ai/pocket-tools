mod bundle;
mod compile;
mod error;
mod hashes;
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
pub use hashes::{BundleHash, NetworkId, NotAHash, RulesHash};
pub use layout::{GENESIS_PATH, HISTORY_DIR, MANIFEST_PATH};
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

/// What a tool is from the day it is made, and never changes: the contents
/// of its `genesis.json`, which every version's bundle carries as it was
/// first written. The tool is named after it: the hash of that file is the
/// network its data lives in. A bundle without one is nobody's tool yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Genesis {
    /// Who made the tool: the public key, in hex, of the device that did.
    /// Only the author publishes its versions.
    pub author: String,
    /// Tells apart two tools the same author makes with the same rules.
    pub nonce: String,
    /// The rules the tool began with: its first version has them, so a
    /// tool's network can only begin one way.
    pub rules: RulesHash,
    /// Only a pointer back to the tool this one was cloned from, which
    /// nobody checks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cloned_from: Option<NetworkId>,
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
    history: BTreeMap<RulesHash, BTreeMap<String, TopicType>>,
    rules_hash: RulesHash,
    genesis: Option<Genesis>,
    network_id: NetworkId,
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
        Ok(topic_id(&self.network_id.to_string(), topic_type, key))
    }

    /// The topic where the tool's author publishes its versions.
    pub fn versions_topic_id(&self) -> TopicId {
        topic_id(&self.network_id.to_string(), VERSIONS_TOPIC_TYPE, "")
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

    /// What the tool is from the day it was made, if it is someone's yet.
    pub fn genesis(&self) -> Option<&Genesis> {
        self.genesis.as_ref()
    }

    /// Today's rules: what the operations this version writes say they were
    /// written under.
    pub fn rules_hash(&self) -> RulesHash {
        self.rules_hash
    }

    /// The rules with this hash: today's, or earlier ones the bundle
    /// carries.
    pub fn rules(&self, rules: &RulesHash) -> Option<&BTreeMap<String, TopicType>> {
        if *rules == self.rules_hash {
            return Some(&self.topic_types);
        }
        self.history.get(rules)
    }

    /// The rules an operation says it was written under, which is what a
    /// stranger claims: anything but a hash names none.
    fn claimed_rules(&self, rules: &str) -> Option<&BTreeMap<String, TopicType>> {
        self.rules(&rules.parse().ok()?)
    }

    pub fn earlier_rules(&self) -> impl Iterator<Item = RulesHash> {
        self.history.keys().copied()
    }

    /// The operation type as the rules with this hash define it.
    pub fn op_type(
        &self,
        rules: &str,
        topic_type: &str,
        op_type: &str,
    ) -> Result<OpTypeLookup<'_>, UnknownOpType> {
        let topic = self
            .claimed_rules(rules)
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

    /// The schema of a kind of short-lived message, as the rules with this
    /// hash define it.
    pub fn ephemeral_schema(
        &self,
        rules: &str,
        topic_type: &str,
        message_type: &str,
    ) -> Result<&Schema, UnknownOpType> {
        let topic = self
            .claimed_rules(rules)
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

    /// The network the tool's data lives in: named after its genesis, the same for
    /// every version. A bundle that is nobody's tool yet stands alone in the
    /// network of its rules.
    pub fn network_id(&self) -> NetworkId {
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

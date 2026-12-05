mod bundle;
mod error;
mod folder;
mod layout;

use std::collections::BTreeMap;

pub use bundle::bundle_hash;
pub use error::ToolError;
pub use layout::is_plain_relative_path;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpType {
    pub rules: OpRules,
    pub notify_source: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OpRules {
    DefinedByTool {
        schema: Value,
        validate_source: String,
    },
    GroupManagement,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub manifest: Manifest,
    pub topic_types: BTreeMap<String, TopicType>,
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
}

impl Tool {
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

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// Only the files under `topics/` count: a tool whose look changes stays
    /// on the same network, one whose rules change becomes another tool.
    pub fn network_id(&self) -> blake3::Hash {
        let mut hasher = blake3::Hasher::new();
        for (path, contents) in &self.files {
            if !path.starts_with(layout::TOPICS_DIR) {
                continue;
            }
            // Length prefixes keep ("ab", "c") and ("a", "bc") apart.
            hasher.update(&(path.len() as u64).to_le_bytes());
            hasher.update(path.as_bytes());
            hasher.update(&(contents.len() as u64).to_le_bytes());
            hasher.update(contents);
        }
        hasher.finalize()
    }
}

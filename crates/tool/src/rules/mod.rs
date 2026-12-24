use std::{borrow::Borrow, collections::BTreeMap, fmt};

use crate::{
    FunctionHash, Genesis, Icon, Manifest, NetworkId, ProblemKind, RulesHash, Schema, ToolBundle,
    TopicId,
    api::CallToOtherTools,
    functions::{FunctionDefinition, ToolFunction},
    sandbox::Script,
};

// Group changes come from p2panda's own group rules, so a tool can react to
// them (notify) but cannot define what they look like or when they are
// valid, nor write an operation of its own by one of these names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GroupOp {
    CreateGroup,
    AddMember,
    RemoveMember,
    Promote,
    Demote,
}

impl GroupOp {
    const ALL: [GroupOp; 5] = [
        GroupOp::CreateGroup,
        GroupOp::AddMember,
        GroupOp::RemoveMember,
        GroupOp::Promote,
        GroupOp::Demote,
    ];

    pub fn named(op_type: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|group_op| group_op.name() == op_type)
    }

    pub fn name(self) -> &'static str {
        match self {
            GroupOp::CreateGroup => "create-group",
            GroupOp::AddMember => "add-member",
            GroupOp::RemoveMember => "remove-member",
            GroupOp::Promote => "promote",
            GroupOp::Demote => "demote",
        }
    }
}

impl fmt::Display for GroupOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

// What a folder under `topics/` may be called: lowercase letters, digits
// and dashes, the same in every file system and in an address.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(String);

impl Name {
    pub(crate) fn parse(name: &str) -> Result<Self, ProblemKind> {
        let usable = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if usable {
            Ok(Name(name.to_string()))
        } else {
            Err(ProblemKind::InvalidName(name.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// Looked up by the text an operation or a call names, which orders as the
// name does.
impl Borrow<str> for Name {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The topic every tool has for its own versions, which no tool can declare:
/// its name is not one a topic type can have.
pub const VERSIONS_TOPIC_TYPE: &str = "$versions";

#[derive(Clone, Debug, PartialEq)]
pub struct TopicType {
    pub private: bool,
    pub op_types: BTreeMap<Name, OpType>,
    pub group_notify: BTreeMap<GroupOp, Script>,
    // Short-lived messages reach only whoever has the tool open and are
    // never stored: a schema is all their rules.
    pub ephemeral_schemas: BTreeMap<Name, Schema>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpType {
    pub schema: Schema,
    pub validate: Script,
    pub notify: Option<Script>,
    /// Where its rules are among the tool's files, to say where a problem is.
    pub folder: String,
}

/// What a tool's files mean, read once: the rules of its topics
/// and the files its interface is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub topic_types: BTreeMap<Name, TopicType>,
    // What was written under earlier rules is still judged by them.
    pub(crate) history: BTreeMap<RulesHash, BTreeMap<Name, TopicType>>,
    pub(crate) rules_hash: RulesHash,
    pub(crate) genesis: Genesis,
    pub(crate) manifest: Manifest,
    pub(crate) icon: Icon,
    pub(crate) bundle: ToolBundle,
    pub(crate) functions: BTreeMap<Name, ToolFunction>,
    pub(crate) external_functions: BTreeMap<Name, FunctionDefinition>,
}

pub enum OpTypeLookup<'a> {
    DefinedByTool(&'a OpType),
    // p2panda's group rules already decided these are valid; the tool may
    // still have declared a notify function for them.
    GroupManagement(GroupOp, Option<&'a Script>),
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum UnknownOpType {
    #[error("this tool does not carry the rules {0}")]
    Rules(RulesHash),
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
fn topic_id(network: &NetworkId, topic_type: &str, key: &str) -> TopicId {
    let mut hasher = blake3::Hasher::new();
    for part in [network.to_string().as_str(), topic_type, key] {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().into()
}

impl Tool {
    /// The same tool, topic type and key give the same topic on every device,
    /// so people find each other's data without being told where it is. `key`
    /// is empty for the one topic of that type the whole tool shares. Only
    /// today's rules name topics: one of a type they dropped can't be opened.
    pub fn topic_id(&self, topic_type: &str, key: &str) -> Result<TopicId, UnknownOpType> {
        if self.is_private(topic_type).is_none() {
            return Err(UnknownOpType::TopicType(topic_type.to_string()));
        }
        Ok(topic_id(&self.network_id(), topic_type, key))
    }

    /// The topic where the tool's author publishes its versions.
    pub fn versions_topic_id(&self) -> TopicId {
        topic_id(&self.network_id(), VERSIONS_TOPIC_TYPE, "")
    }

    /// Whether topics of this type are private by today's rules; `None` if
    /// they have no such type.
    pub fn is_private(&self, topic_type: &str) -> Option<bool> {
        self.topic_types
            .get(topic_type)
            .map(|topic_type| topic_type.private)
    }

    pub fn genesis(&self) -> &Genesis {
        &self.genesis
    }

    /// Today's rules: what the operations this version writes say they were
    /// written under.
    pub fn rules_hash(&self) -> RulesHash {
        self.rules_hash
    }

    /// The rules with this hash: today's, or earlier ones the bundle
    /// carries. Every tool carries the rules of no files, which have no
    /// topic type, whether it ever had them or not: there is nothing of
    /// them to keep under `history/`.
    pub fn rules(&self, rules: &RulesHash) -> Option<&BTreeMap<Name, TopicType>> {
        static NO_TOPIC_TYPES: BTreeMap<Name, TopicType> = BTreeMap::new();
        if *rules == self.rules_hash {
            return Some(&self.topic_types);
        }
        if *rules == RulesHash::of_no_files() {
            return Some(&NO_TOPIC_TYPES);
        }
        self.history.get(rules)
    }

    /// The operation type as the rules with this hash define it.
    pub fn op_type(
        &self,
        rules: &RulesHash,
        topic_type: &str,
        op_type: &str,
    ) -> Result<OpTypeLookup<'_>, UnknownOpType> {
        let topic = self
            .rules(rules)
            .ok_or(UnknownOpType::Rules(*rules))?
            .get(topic_type)
            .ok_or_else(|| UnknownOpType::TopicType(topic_type.to_string()))?;
        if topic.private
            && let Some(group_op) = GroupOp::named(op_type)
        {
            return Ok(OpTypeLookup::GroupManagement(
                group_op,
                topic.group_notify.get(&group_op),
            ));
        }
        topic
            .op_types
            .get(op_type)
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
        rules: &RulesHash,
        topic_type: &str,
        message_type: &str,
    ) -> Result<&Schema, UnknownOpType> {
        let topic = self
            .rules(rules)
            .ok_or(UnknownOpType::Rules(*rules))?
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

    pub fn name(&self) -> &str {
        &self.manifest.name
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    pub fn icon(&self) -> &Icon {
        &self.icon
    }

    /// What the person's other tools can call, by the name of its
    /// folder in `functions/`.
    pub fn functions(&self) -> &BTreeMap<Name, ToolFunction> {
        &self.functions
    }

    pub fn function(&self, definition: &FunctionHash) -> Option<&ToolFunction> {
        self.functions
            .values()
            .find(|function| function.definition.hash == *definition)
    }

    /// What it calls on the person's other tools, by the name its code calls
    /// it by.
    pub fn external_functions(&self) -> &BTreeMap<Name, FunctionDefinition> {
        &self.external_functions
    }

    /// The external function that `call` calls; otherwise why it can't.
    pub fn external_function_called(
        &self,
        call: &CallToOtherTools,
    ) -> Result<&FunctionDefinition, String> {
        let (CallToOtherTools::CallOne { name, .. } | CallToOtherTools::CallAll { name, .. }) =
            call;
        let Some(definition) = self.external_functions.get(name.as_str()) else {
            return Err(format!("there is no external-functions/{name}.json"));
        };
        if matches!(call, CallToOtherTools::CallAll { .. }) && !definition.is_read_only() {
            return Err("what writes is called on one tool, with callOne".into());
        }
        Ok(definition)
    }

    /// One of the files its page is made of, by its path there, such as
    /// `index.html`: all its frame can load.
    pub fn ui_file(&self, path: &str) -> Option<&[u8]> {
        self.bundle.ui_file(path).map(Vec::as_slice)
    }

    /// The network the tool's data lives in: named after its genesis, the
    /// same for every version.
    pub fn network_id(&self) -> NetworkId {
        self.genesis.network_id()
    }

    /// Its files as written, to keep them, share them or write the next
    /// version from them. What they mean is asked of the tool.
    pub fn bundle(&self) -> &ToolBundle {
        &self.bundle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_type_is_part_of_the_topic() {
        let network = NetworkId::of(b"network");
        assert_ne!(
            topic_id(&network, "items", "a"),
            topic_id(&network, "games", "a")
        );
        assert_ne!(
            topic_id(&network, "item", "sa"),
            topic_id(&network, "items", "a")
        );
        assert_ne!(
            topic_id(&network, "items", ""),
            topic_id(&NetworkId::of(b"other network"), "items", "")
        );
    }
}

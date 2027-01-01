use std::{
    borrow::Borrow,
    collections::{BTreeMap, HashSet},
    fmt,
};

use serde::Deserialize;

use crate::{
    DefinitionHash, Genesis, Icon, Manifest, NetworkId, PreferredLanguages, ProblemKind, RulesHash,
    Schema, ToolBundle, ToolId, ToolLanguage, ToolTexts, TopicId, Translation,
    queries_and_mutations::{Code, Definition, Mutation, Query},
    sandbox::Script,
};

// p2panda says what these look like and when they are valid: a tool can only
// notify of them.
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

// Only characters that are the same in every file system and in an address.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct Name(String);

impl TryFrom<String> for Name {
    type Error = ProblemKind;

    fn try_from(name: String) -> Result<Self, ProblemKind> {
        Name::parse(&name)
    }
}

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

/// No tool can declare it: a `Name` has no `$`.
pub const VERSIONS_TOPIC_TYPE: &str = "$versions";

#[derive(Clone, Debug, PartialEq)]
pub struct TopicType {
    /// Whether each topic of this type is a group, with its members.
    pub group: bool,
    pub op_types: BTreeMap<Name, OpType>,
    pub group_notify: BTreeMap<GroupOp, Script>,
    // Never stored, so a schema is all their rules.
    pub ephemeral_schemas: BTreeMap<Name, Schema>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpType {
    pub schema: Schema,
    pub validate: Script,
    pub notify: Option<Script>,
    pub folder: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub topic_types: BTreeMap<Name, TopicType>,
    // What was written under these rules is still judged by them.
    pub(crate) history: BTreeMap<RulesHash, BTreeMap<Name, TopicType>>,
    pub(crate) rules_hash: RulesHash,
    pub(crate) genesis: Genesis,
    pub(crate) manifest: Manifest,
    pub(crate) icon: Icon,
    pub(crate) bundle: ToolBundle,
    pub(crate) queries: BTreeMap<Name, Query>,
    pub(crate) mutations: BTreeMap<Name, Mutation>,
    pub(crate) translations: BTreeMap<ToolLanguage, Translation>,
}

pub enum OpTypeLookup<'a> {
    DefinedByTool(&'a OpType),
    // With the tool's notify for it, if it has one.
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
    /// `key` is empty for the one topic of that type the whole tool shares.
    pub fn topic_id(&self, topic_type: &str, key: &str) -> Result<TopicId, UnknownOpType> {
        if self.is_group(topic_type).is_none() {
            return Err(UnknownOpType::TopicType(topic_type.to_string()));
        }
        Ok(topic_id(&self.network_id(), topic_type, key))
    }

    pub fn versions_topic_id(&self) -> TopicId {
        topic_id(&self.network_id(), VERSIONS_TOPIC_TYPE, "")
    }

    pub fn is_group(&self, topic_type: &str) -> Option<bool> {
        self.topic_types
            .get(topic_type)
            .map(|topic_type| topic_type.group)
    }

    pub fn genesis(&self) -> &Genesis {
        &self.genesis
    }

    pub fn rules_hash(&self) -> RulesHash {
        self.rules_hash
    }

    /// Every tool has the rules of no files, which `history/` can't hold.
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
        if topic.group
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

    pub fn queries(&self) -> &BTreeMap<Name, Query> {
        &self.queries
    }

    pub fn mutations(&self) -> &BTreeMap<Name, Mutation> {
        &self.mutations
    }

    pub fn exported_query(&self, definition: &DefinitionHash) -> Option<&Query> {
        self.queries
            .values()
            .find(|query| query.0.is_exported_as(definition))
    }

    pub fn exported_mutation(&self, definition: &DefinitionHash) -> Option<&Mutation> {
        self.mutations
            .values()
            .find(|mutation| mutation.0.is_exported_as(definition))
    }

    pub fn answers_other_tools(&self, definition: &DefinitionHash) -> bool {
        self.exported_query(definition).is_some() || self.exported_mutation(definition).is_some()
    }

    /// Each with its folder, such as `queries/list`.
    fn own_code(&self) -> impl Iterator<Item = (String, &Code)> {
        let queries = self.queries.iter();
        let queries = queries.map(|(name, query)| (format!("queries/{name}"), &query.0));
        let mutations = self.mutations.iter();
        let mutations =
            mutations.map(|(name, mutation)| (format!("mutations/{name}"), &mutation.0));
        queries.chain(mutations)
    }

    /// What its queries and mutations take and give, each with its folder.
    pub fn own_definitions(&self) -> impl Iterator<Item = (String, &Definition)> {
        self.own_code()
            .map(|(folder, code)| (folder, &code.definition))
    }

    /// As `own_definitions`, only of those other tools can call.
    pub fn exported_definitions(&self) -> impl Iterator<Item = (String, &Definition)> {
        self.own_code()
            .filter(|(_, code)| code.is_exported)
            .map(|(folder, code)| (folder, &code.definition))
    }

    /// What it calls in other tools, each once, with the first file that says so.
    pub fn external_definitions(&self) -> impl Iterator<Item = (String, &Definition)> {
        let mut seen = HashSet::new();
        self.own_code()
            .flat_map(|(folder, code)| {
                let queries = code.external_queries.iter().map(|it| ("queries", it));
                let mutations = code.external_mutations.iter().map(|it| ("mutations", it));
                queries
                    .chain(mutations)
                    .map(move |(kind, (name, definition))| {
                        (format!("{folder}/external-{kind}/{name}.json"), definition)
                    })
            })
            .filter(move |(_, definition)| seen.insert(definition.hash))
    }

    pub fn translation(&self, language: &ToolLanguage) -> Option<&Translation> {
        self.translations.get(language)
    }

    pub fn name_for(&self, preferred: &PreferredLanguages) -> &str {
        self.manifest.name_for(preferred)
    }

    pub fn texts_for(&self, preferred: &PreferredLanguages) -> ToolTexts {
        let language = self.manifest.language_for(preferred);
        let translation = language.and_then(|language| self.translation(language));
        ToolTexts::new(&self.manifest, preferred, translation.cloned())
    }

    /// Of a query or a mutation this tool has or calls.
    pub fn title_for<'a>(
        &'a self,
        preferred: &PreferredLanguages,
        definition: &'a Definition,
    ) -> &'a str {
        let name = self.name_of(definition);
        let title_in = |language: Option<&ToolLanguage>| {
            self.translation(language?)?.definition_titles.get(name?)
        };
        title_in(self.manifest.language_for(preferred)).unwrap_or(&definition.title)
    }

    /// That of its folder, or the one the code calls it by.
    fn name_of(&self, definition: &Definition) -> Option<&Name> {
        let queries = self.queries.iter().map(|(name, query)| (name, &query.0));
        let mutations = self.mutations.iter();
        let mutations = mutations.map(|(name, mutation)| (name, &mutation.0));
        let own_code = queries.chain(mutations);
        let own = own_code.clone().filter(|(_, code)| code.is_exported);
        let own = own.map(|(name, code)| (name, &code.definition));
        let external = own_code
            .flat_map(|(_, code)| code.external_queries.iter().chain(&code.external_mutations));
        let mut known = own.chain(external);
        known.find_map(|(name, known)| (known.hash == definition.hash).then_some(name))
    }

    pub fn ui_file(&self, path: &str) -> Option<&[u8]> {
        self.bundle.ui_file(path).map(Vec::as_slice)
    }

    pub fn id(&self) -> ToolId {
        self.network_id().tool_id()
    }

    pub fn network_id(&self) -> NetworkId {
        self.genesis.network_id()
    }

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

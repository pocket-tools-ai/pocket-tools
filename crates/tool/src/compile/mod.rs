pub(crate) mod problems;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::{
    GroupOp, Name, OpType, Problem, ProblemKind, RulesHash, Schema, Tool, ToolBundle, ToolError,
    TopicType,
    bundle::{
        layout::{
            self, CODE_FILE, DEFINITION_FILE, EPHEMERAL_DIR, EXTERNAL_MUTATIONS_DIR,
            EXTERNAL_QUERIES_DIR, MANIFEST_PATH, MUTATIONS_DIR, OpTypeFiles, QUERIES_DIR,
            RULES_DIR, SCHEMA_FILE, TOPIC_CONFIG_FILE, TOPICS_DIR, TopicTypeFiles, VALIDATE_FILE,
            is_a_rule, is_written_only_by_the_app,
        },
        lineage,
    },
    queries_and_mutations::{Code, Definition, DefinitionOf, Mutation, Query},
    sandbox::Script,
    translations::translations,
};

/// What still works of files that no longer make a tool: enough to edit them, never to run
/// them.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolToRepair {
    /// Its rules are whole. Its name and icon may be empty, and what doesn't work is left out.
    pub tool: Tool,
    pub problems: Vec<Problem>,
}

/// Plays no scenarios: that is for checking a tool, not for running it.
pub(crate) fn compile(bundle: ToolBundle) -> Result<Tool, ToolError> {
    match compile_what_works(bundle) {
        (Some(tool), problems) if problems.is_empty() => Ok(tool),
        (_, problems) => Err(ToolError(problems)),
    }
}

/// Every later version carries the genesis and the rules as they are, and the operations
/// written are judged by them: what is wrong there, no edit repairs.
pub(crate) fn compile_for_repair(bundle: ToolBundle) -> Result<ToolToRepair, ToolError> {
    let is_beyond_repair =
        |problem: &Problem| is_a_rule(&problem.file) || is_written_only_by_the_app(&problem.file);
    match compile_what_works(bundle) {
        (Some(tool), problems) if !problems.iter().any(is_beyond_repair) => {
            Ok(ToolToRepair { tool, problems })
        }
        (_, problems) => Err(ToolError(problems)),
    }
}

/// None without a genesis, which says which tool it is.
fn compile_what_works(bundle: ToolBundle) -> (Option<Tool>, Vec<Problem>) {
    let files = bundle.files();
    let mut problems = Vec::new();
    let manifest = layout::manifest(files, &mut problems);
    // One that can't be read whole must not hide what else is wrong.
    let manifest = manifest.or_else(|| bundle.name_and_icon());
    let icon = manifest.as_ref().and_then(|manifest| {
        problems.extend(layout::misplaced(files, manifest));
        layout::icon(files, manifest, &mut problems)
    });
    let translations = manifest
        .as_ref()
        .map(|manifest| translations(files, manifest, &mut problems))
        .unwrap_or_default();
    let rules_files = layout::rules_files(files);
    let topic_types_files = layout::sort_topics(&rules_files, RULES_DIR, &mut problems);
    let mut topic_types = topic_types(topic_types_files, RULES_DIR, &mut problems);
    add_notifications(files, &rules_files, &mut topic_types, &mut problems);
    let exported = manifest.clone().unwrap_or_default();
    let queries = own_code(
        QUERIES_DIR,
        "query",
        &exported.exported_queries,
        files,
        &mut problems,
    );
    let mutations = own_code(
        MUTATIONS_DIR,
        "mutate",
        &exported.exported_mutations,
        files,
        &mut problems,
    );
    let mut history = BTreeMap::new();
    for (hash, earlier_files) in lineage::history(files, &mut problems) {
        let prefix = format!("{}{hash}/", layout::HISTORY_DIR);
        // Or somebody could slip other rules into the past.
        if layout::rules_hash(&earlier_files) != hash {
            problems.push(Problem::new(
                prefix.trim_end_matches('/'),
                ProblemKind::HistoryMismatch,
            ));
            continue;
        }
        let earlier = layout::sort_topics(&earlier_files, &prefix, &mut problems);
        history.insert(hash, self::topic_types(earlier, &prefix, &mut problems));
    }
    for earlier in history.values() {
        for (name, was) in earlier {
            let changed = topic_types
                .get(name)
                .is_some_and(|now| now.private != was.private);
            if changed {
                problems.push(Problem::new(
                    format!("{RULES_DIR}{TOPICS_DIR}{name}/{TOPIC_CONFIG_FILE}"),
                    ProblemKind::PrivacyChanged(if was.private { "private" } else { "public" }),
                ));
            }
        }
    }
    let rules_hash = layout::rules_hash(&rules_files);
    let genesis = lineage::genesis(files, &mut problems);
    // An operation's rules say when it was written, so each set of rules has one
    // place in the past. Rules with no files are never kept there, and can come
    // back: nothing is written under them.
    if history.contains_key(&rules_hash) {
        problems.push(Problem::new(
            format!("{}{rules_hash}", layout::HISTORY_DIR),
            ProblemKind::RulesCameBack,
        ));
    }
    if let Some(genesis) = &genesis
        && genesis.rules != rules_hash
        && genesis.rules != RulesHash::of_no_files()
        && !history.contains_key(&genesis.rules)
    {
        problems.push(Problem::new(
            layout::GENESIS_PATH,
            ProblemKind::GenesisRulesMissing,
        ));
    }
    let tool = genesis.map(|genesis| Tool {
        topic_types,
        history,
        rules_hash,
        genesis,
        manifest: manifest.unwrap_or_default(),
        icon: icon.unwrap_or_default(),
        bundle,
        queries: queries.map(|(name, code)| (name, Query(code))).collect(),
        mutations: mutations
            .map(|(name, code)| (name, Mutation(code)))
            .collect(),
        translations,
    });
    (tool, problems)
}

/// Those in `dir`, whose code exports `function`.
fn own_code(
    dir: &str,
    function: &str,
    exported: &BTreeSet<String>,
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> impl Iterator<Item = (Name, Code)> + use<> {
    let is_query = dir == QUERIES_DIR;
    let own_code_files = layout::queries_or_mutations(dir, files, problems);
    for name in exported {
        if !own_code_files.contains_key(name.as_str()) {
            problems.push(Problem::new(
                MANIFEST_PATH,
                ProblemKind::ExportsNothing(format!("{dir}{name}")),
            ));
        }
    }
    let mut found = Vec::new();
    let mut folders_by_definition = BTreeMap::new();
    for (name, own_files) in own_code_files {
        let is_exported = exported.contains(name.as_str());
        let folder = format!("{dir}{name}");
        let problems_before = problems.len();
        let mut external = |dir: &str, definitions: BTreeMap<Name, Value>, is_query: bool| {
            let read = definitions.into_iter().filter_map(|(name, json)| {
                let file = format!("{folder}/{dir}{name}.json");
                Some((
                    name,
                    definition(json, DefinitionOf::Exported, is_query, file, problems)?,
                ))
            });
            read.collect::<BTreeMap<_, _>>()
        };
        let external_queries = external(EXTERNAL_QUERIES_DIR, own_files.external_queries, true);
        let external_mutations =
            external(EXTERNAL_MUTATIONS_DIR, own_files.external_mutations, false);
        if is_query && !external_mutations.is_empty() {
            problems.push(Problem::new(
                format!("{folder}/{}", EXTERNAL_MUTATIONS_DIR.trim_end_matches('/')),
                ProblemKind::QueryThatMutates,
            ));
        }
        let definition_file = format!("{folder}/{DEFINITION_FILE}");
        let of = if is_exported {
            DefinitionOf::Exported
        } else {
            DefinitionOf::Internal
        };
        let definition = match own_files.definition {
            Some(json) => definition(json, of, is_query, definition_file, problems),
            None => {
                add_if_missing(definition_file, files, problems);
                None
            }
        };
        let code_file = format!("{folder}/{CODE_FILE}");
        let Some(source) = own_files.source else {
            add_if_missing(code_file, files, problems);
            continue;
        };
        let Some(script) = compiled_script(source, function, code_file, problems) else {
            continue;
        };
        let Some(definition) = definition.filter(|_| problems.len() == problems_before) else {
            continue;
        };
        if is_exported
            && let Some(earlier) = folders_by_definition.insert(definition.hash, folder.clone())
        {
            problems.push(Problem::new(
                folder,
                ProblemKind::DefinitionRepeated(earlier),
            ));
        }
        let code = Code {
            definition,
            is_exported,
            external_queries,
            external_mutations,
            script,
        };
        found.push((name, code));
    }
    found.into_iter()
}

fn add_if_missing(file: String, files: &BTreeMap<String, Vec<u8>>, problems: &mut Vec<Problem>) {
    // One that could not be read is a problem already.
    if !files.contains_key(&file) {
        problems.push(Problem::new(file, ProblemKind::MissingFile));
    }
}

/// Its annotations must say the same as where it is. An internal one may say
/// nothing.
fn definition(
    json: Value,
    of: DefinitionOf,
    is_of_query: bool,
    file: String,
    problems: &mut Vec<Problem>,
) -> Option<Definition> {
    let read = Definition::read(json, of).and_then(|definition| {
        match (is_of_query, definition.is_read_only()) {
            (true, false) if of == DefinitionOf::Exported => Err(ProblemKind::QueryThatWrites),
            (false, true) => Err(ProblemKind::MutationThatOnlyReads),
            _ => Ok(definition),
        }
    });
    read.map_err(|kind| problems.push(Problem::new(file, kind)))
        .ok()
}

fn topic_types(
    topic_types_files: BTreeMap<Name, TopicTypeFiles>,
    prefix: &str,
    problems: &mut Vec<Problem>,
) -> BTreeMap<Name, TopicType> {
    let mut topic_types = BTreeMap::new();
    for (name, topic_files) in topic_types_files {
        if let Some(topic_type) = topic_type(prefix, &name, topic_files, problems) {
            topic_types.insert(name, topic_type);
        }
    }
    topic_types
}

fn topic_type(
    prefix: &str,
    name: &Name,
    topic_files: TopicTypeFiles,
    problems: &mut Vec<Problem>,
) -> Option<TopicType> {
    let Some(config) = topic_files.config else {
        problems.push(Problem::new(
            format!("{prefix}{TOPICS_DIR}{name}/{TOPIC_CONFIG_FILE}"),
            ProblemKind::MissingFile,
        ));
        return None;
    };
    let mut op_types = BTreeMap::new();
    for (op_name, op_files) in topic_files.op_types {
        let folder = format!("{prefix}{TOPICS_DIR}{name}/ops/{op_name}");
        if GroupOp::named(op_name.as_str()).is_some() {
            problems.push(Problem::new(folder, ProblemKind::GroupOpRedefined));
        } else if let Some(op_type) = op_type(&folder, op_files, problems) {
            op_types.insert(op_name, op_type);
        }
    }
    let ephemeral_schemas = topic_files
        .ephemeral_schemas
        .into_iter()
        .filter_map(|(message_type, json)| {
            let file =
                format!("{prefix}{TOPICS_DIR}{name}/{EPHEMERAL_DIR}{message_type}/{SCHEMA_FILE}");
            Some((message_type, compiled_schema(json, file, problems)?))
        })
        .collect();
    Some(TopicType {
        private: config.private,
        op_types,
        group_notify: BTreeMap::new(),
        ephemeral_schemas,
    })
}

fn op_type(folder: &str, op_files: OpTypeFiles, problems: &mut Vec<Problem>) -> Option<OpType> {
    let (Some(schema), Some(validate_source)) = (op_files.schema, op_files.validate_source) else {
        problems.push(Problem::new(folder, ProblemKind::IncompleteOpType));
        return None;
    };
    let schema = compiled_schema(schema, format!("{folder}/{SCHEMA_FILE}"), problems);
    let validate = compiled_script(
        validate_source,
        "validate",
        format!("{folder}/{VALIDATE_FILE}"),
        problems,
    );
    Some(OpType {
        schema: schema?,
        validate: validate?,
        notify: None,
        folder: folder.to_string(),
    })
}

fn add_notifications(
    files: &BTreeMap<String, Vec<u8>>,
    rules_files: &BTreeMap<String, Vec<u8>>,
    topic_types: &mut BTreeMap<Name, TopicType>,
    problems: &mut Vec<Problem>,
) {
    for file in layout::notifications(files, problems) {
        let script = compiled_script(file.source, "notify", file.path.clone(), problems);
        let topic_type = topic_types.get_mut(&file.topic_type);
        if let Some(group_op) = GroupOp::named(file.op_type.as_str())
            && let Some(topic_type) = topic_type
        {
            if !topic_type.private {
                problems.push(Problem::new(file.path, ProblemKind::GroupOpInPublicTopic));
            } else if let Some(script) = script {
                topic_type.group_notify.insert(group_op, script);
            }
            continue;
        }
        let op_type = topic_type.and_then(|found| found.op_types.get_mut(&file.op_type));
        if let Some(op_type) = op_type {
            op_type.notify = script;
            continue;
        }
        // One whose own files are wrong is a problem already.
        let folder = format!("{TOPICS_DIR}{}/ops/{}/", file.topic_type, file.op_type);
        if !rules_files.keys().any(|path| path.starts_with(&folder)) {
            problems.push(Problem::new(file.path, ProblemKind::NotifiesNothing));
        }
    }
}

fn compiled_schema(json: Value, file: String, problems: &mut Vec<Problem>) -> Option<Schema> {
    Schema::compile(json)
        .map_err(|reason| problems.push(Problem::new(file, ProblemKind::InvalidSchema(reason))))
        .ok()
}

fn compiled_script(
    source: String,
    function: &str,
    file: String,
    problems: &mut Vec<Problem>,
) -> Option<Script> {
    Script::compile(source, function)
        .map_err(|error| problems.push(Problem::new(file, error.into())))
        .ok()
}

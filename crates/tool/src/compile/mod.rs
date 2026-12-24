pub(crate) mod problems;

use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    GroupOp, Name, OpType, Problem, ProblemKind, RulesHash, Schema, Tool, ToolBundle, ToolError,
    TopicType,
    bundle::{
        layout::{
            self, DEFINITION_FILE, EPHEMERAL_DIR, EXTERNAL_FUNCTIONS_DIR, FUNCTION_CODE_FILE,
            FUNCTIONS_DIR, OpTypeFiles, RULES_DIR, SCHEMA_FILE, TOPIC_CONFIG_FILE, TOPICS_DIR,
            TopicTypeFiles, VALIDATE_FILE,
        },
        lineage,
    },
    functions::{FunctionDefinition, ToolFunction},
    sandbox::Script,
};

/// The tool a bundle's files make, with every schema and script compiled;
/// otherwise every problem found. Its scenarios are not played: that is for
/// whoever checks a draft, not for every device that runs the tool.
pub(crate) fn compile(bundle: ToolBundle) -> Result<Tool, ToolError> {
    let files = bundle.files();
    let mut problems = Vec::new();
    let manifest = layout::manifest(files, &mut problems);
    let icon = manifest.as_ref().and_then(|manifest| {
        problems.extend(layout::misplaced(files, manifest));
        layout::icon(files, manifest, &mut problems)
    });
    let rules_files = layout::rules_files(files);
    let topic_types_files = layout::sort_topics(&rules_files, RULES_DIR, &mut problems);
    let mut topic_types = topic_types(topic_types_files, RULES_DIR, &mut problems);
    add_notifications(files, &rules_files, &mut topic_types, &mut problems);
    let functions = functions(files, &mut problems);
    let external_functions = external_functions(files, &mut problems);
    let mut history = BTreeMap::new();
    for (hash, earlier_files) in lineage::history(files, &mut problems) {
        let prefix = format!("{}{hash}/", layout::HISTORY_DIR);
        // Named by what they hold, so nobody can slip other rules into the
        // past.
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
    // Each set of rules has one place in the tool's past, which is how an
    // operation's rules say when it was written. Rules with no files have
    // none to keep under `history/`, and may come back: nothing is ever
    // written under them.
    if history.contains_key(&rules_hash) {
        problems.push(Problem::new(
            format!("{}{rules_hash}", layout::HISTORY_DIR),
            ProblemKind::RulesCameBack,
        ));
    }
    // The rules it began with are still in it: today's, or among the
    // earlier ones it carries.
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
    let (Some(genesis), Some(manifest), Some(icon), true) =
        (genesis, manifest, icon, problems.is_empty())
    else {
        return Err(ToolError(problems));
    };
    Ok(Tool {
        topic_types,
        history,
        rules_hash,
        genesis,
        manifest,
        icon,
        bundle,
        functions,
        external_functions,
    })
}

fn functions(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> BTreeMap<Name, ToolFunction> {
    let mut functions = BTreeMap::new();
    let mut folders_by_definition = BTreeMap::new();
    for (name, function_files) in layout::function_files(files, problems) {
        let folder = format!("{FUNCTIONS_DIR}{name}");
        let (Some(json), Some(source)) = (function_files.definition, function_files.source) else {
            // A file that could not be read has been told of already.
            let has = |file| files.contains_key(&format!("{folder}/{file}"));
            if !has(DEFINITION_FILE) || !has(FUNCTION_CODE_FILE) {
                problems.push(Problem::new(folder, ProblemKind::IncompleteFunction));
            }
            continue;
        };
        let definition = definition(json, format!("{folder}/{DEFINITION_FILE}"), problems);
        let script_file = format!("{folder}/{FUNCTION_CODE_FILE}");
        let script = compiled_script(source, "call", script_file, problems);
        let (Some(definition), Some(script)) = (definition, script) else {
            continue;
        };
        if let Some(earlier) = folders_by_definition.insert(definition.hash, folder.clone()) {
            problems.push(Problem::new(folder, ProblemKind::FunctionRepeated(earlier)));
        }
        functions.insert(name, ToolFunction { definition, script });
    }
    functions
}

fn external_functions(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> BTreeMap<Name, FunctionDefinition> {
    let mut external_functions = BTreeMap::new();
    for (name, json) in layout::external_function_files(files, problems) {
        let file = format!("{EXTERNAL_FUNCTIONS_DIR}{name}.json");
        if let Some(definition) = definition(json, file, problems) {
            external_functions.insert(name, definition);
        }
    }
    external_functions
}

fn definition(
    json: Value,
    file: String,
    problems: &mut Vec<Problem>,
) -> Option<FunctionDefinition> {
    FunctionDefinition::read(json)
        .map_err(|kind| problems.push(Problem::new(file, kind)))
        .ok()
}

/// The topic types these files make. `prefix` goes in front of the file each
/// problem names, for rules kept under `history/`.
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

/// Puts each of the tool's notifications with the operation type it shows,
/// which today's rules must have.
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
        // One whose own files are wrong has been told of already.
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

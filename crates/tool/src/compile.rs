use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    GROUP_OP_TYPES, OpRules, OpType, Problem, ProblemKind, Tool, ToolError, ToolIdentity,
    TopicType,
    layout::{
        self, EPHEMERAL_DIR, NOTIFY_FILE, OpTypeFiles, SCHEMA_FILE, TOPIC_CONFIG_FILE, TOPICS_DIR,
        TopicTypeFiles, VALIDATE_FILE,
    },
    sandbox::Script,
    schema::Schema,
};

/// The tool a bundle's files make, with every schema and script compiled and
/// its scenarios played; otherwise every problem found. Their paths are
/// already known to be plain.
pub(crate) fn compile(files: BTreeMap<String, Vec<u8>>) -> Result<Tool, ToolError> {
    let mut problems = Vec::new();
    let (manifest, topic_types_files) = layout::sort(&files, &mut problems);
    let topic_types = topic_types(topic_types_files, "", &mut problems);
    let mut history = BTreeMap::new();
    for (hash, earlier_files) in layout::history(&files, &mut problems) {
        let prefix = format!("{}{hash}/", layout::HISTORY_DIR);
        // Named by what they hold, so nobody can slip other rules into the
        // past.
        if layout::rules_hash(&earlier_files).to_hex().as_str() != hash {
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
                    format!("{TOPICS_DIR}{name}/{TOPIC_CONFIG_FILE}"),
                    ProblemKind::PrivacyChanged(if was.private { "private" } else { "public" }),
                ));
            }
        }
    }
    let rules_hash = layout::rules_hash(&files);
    // Each set of rules has one place in the tool's past, which is how an
    // operation's rules say when it was written.
    if history.contains_key(rules_hash.to_hex().as_str()) {
        problems.push(Problem::new(
            format!("{}{}", layout::HISTORY_DIR, rules_hash.to_hex()),
            ProblemKind::RulesCameBack,
        ));
    }
    let Some(manifest) = manifest.filter(|_| problems.is_empty()) else {
        return Err(ToolError(problems));
    };
    let identity = match identity(&manifest, &files) {
        Ok(identity) => identity,
        Err(problem) => return Err(ToolError(vec![problem])),
    };
    let network_id = match &identity {
        Some(identity) => identity.network_id(),
        None => rules_hash,
    };
    let tool = Tool {
        manifest,
        topic_types,
        history,
        rules_hash,
        identity,
        network_id,
        files,
    };
    // Rules that run but don't do what the tool says are as broken.
    let problems = crate::scenarios::play(&tool);
    if !problems.is_empty() {
        return Err(ToolError(problems));
    }
    Ok(tool)
}

/// Whose tool these files are and which one. The bundle a tool began as is
/// named by its own hash; a later version says which bundle that was.
fn identity(
    manifest: &crate::Manifest,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<Option<ToolIdentity>, Problem> {
    let Some(author) = manifest.author.clone() else {
        return Ok(None);
    };
    let original_bundle_hash = match &manifest.original_bundle_hash {
        Some(original) => original.clone(),
        None => crate::bundle::hash(files).map_err(|error| {
            Problem::new(
                layout::MANIFEST_PATH,
                ProblemKind::FailedToLoad(format!("could not be zipped: {error}")),
            )
        })?,
    };
    Ok(Some(ToolIdentity {
        author,
        original_bundle_hash,
    }))
}

/// The topic types these files make. `prefix` goes in front of the file each
/// problem names, for rules kept under `history/`.
fn topic_types(
    topic_types_files: BTreeMap<String, TopicTypeFiles>,
    prefix: &str,
    problems: &mut Vec<Problem>,
) -> BTreeMap<String, TopicType> {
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
    name: &str,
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
        if let Some(op_type) = op_type(&folder, &op_name, config.private, op_files, problems) {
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
        ephemeral_schemas,
    })
}

fn op_type(
    folder: &str,
    op_type: &str,
    topic_is_private: bool,
    op_files: OpTypeFiles,
    problems: &mut Vec<Problem>,
) -> Option<OpType> {
    let mut wrong = |kind| {
        problems.push(Problem::new(folder, kind));
        None
    };
    let rules = if GROUP_OP_TYPES.contains(&op_type) {
        if !topic_is_private {
            return wrong(ProblemKind::GroupOpInPublicTopic);
        }
        if op_files.schema.is_some() || op_files.validate_source.is_some() {
            return wrong(ProblemKind::GroupOpRedefined);
        }
        OpRules::GroupManagement
    } else {
        let (Some(schema), Some(validate_source)) = (op_files.schema, op_files.validate_source)
        else {
            return wrong(ProblemKind::IncompleteOpType);
        };
        let schema = compiled_schema(schema, format!("{folder}/{SCHEMA_FILE}"), problems);
        let validate = compiled_script(
            validate_source,
            "validate",
            format!("{folder}/{VALIDATE_FILE}"),
            problems,
        );
        OpRules::DefinedByTool {
            schema: schema?,
            validate: validate?,
        }
    };
    let notify = match op_files.notify_source {
        Some(source) => Some(compiled_script(
            source,
            "notify",
            format!("{folder}/{NOTIFY_FILE}"),
            problems,
        )?),
        None => None,
    };
    Some(OpType { rules, notify })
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

use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    GROUP_OP_TYPES, OpRules, OpType, Problem, ProblemKind, Tool, ToolError, TopicType,
    layout::{
        self, EPHEMERAL_DIR, NOTIFY_FILE, OpTypeFiles, SCHEMA_FILE, TOPIC_CONFIG_FILE, TOPICS_DIR,
        TopicTypeFiles, VALIDATE_FILE,
    },
    sandbox::Script,
    schema::Schema,
};

/// The tool a bundle's files make, with every schema and script compiled and
/// its scenarios played. Their paths are already known to be plain.
pub(crate) fn compile(files: BTreeMap<String, Vec<u8>>) -> Result<Tool, ToolError> {
    let (manifest, topic_types_files) = layout::sort(&files)?;
    let mut problems = Vec::new();
    let topic_types = topic_types_files
        .into_iter()
        .map(|(name, topic_files)| {
            let topic_type = topic_type(&name, topic_files, &mut problems)?;
            Ok((name, topic_type))
        })
        .collect::<Result<_, ToolError>>()?;
    if !problems.is_empty() {
        return Err(ToolError::Rules(problems));
    }
    let tool = Tool {
        manifest,
        topic_types,
        network_id: layout::network_id(&files),
        files,
    };
    // Rules that run but don't do what the tool says are as broken.
    let problems = crate::scenarios::play(&tool);
    if !problems.is_empty() {
        return Err(ToolError::Rules(problems));
    }
    Ok(tool)
}

fn topic_type(
    name: &str,
    topic_files: TopicTypeFiles,
    problems: &mut Vec<Problem>,
) -> Result<TopicType, ToolError> {
    let config = topic_files
        .config
        .ok_or_else(|| ToolError::MissingFile(format!("{TOPICS_DIR}{name}/{TOPIC_CONFIG_FILE}")))?;
    let mut op_types = BTreeMap::new();
    for (op_name, op_files) in topic_files.op_types {
        if let Some(op_type) = op_type(name, &op_name, config.private, op_files, problems)? {
            op_types.insert(op_name, op_type);
        }
    }
    let ephemeral_schemas = topic_files
        .ephemeral_schemas
        .into_iter()
        .filter_map(|(message_type, json)| {
            let file = format!("{TOPICS_DIR}{name}/{EPHEMERAL_DIR}{message_type}/{SCHEMA_FILE}");
            Some((message_type, compiled_schema(json, file, problems)?))
        })
        .collect();
    Ok(TopicType {
        private: config.private,
        op_types,
        ephemeral_schemas,
    })
}

fn op_type(
    topic_type: &str,
    op_type: &str,
    topic_is_private: bool,
    op_files: OpTypeFiles,
    problems: &mut Vec<Problem>,
) -> Result<Option<OpType>, ToolError> {
    let folder = format!("{TOPICS_DIR}{topic_type}/ops/{op_type}");
    let names = || (topic_type.to_string(), op_type.to_string());
    let rules = if GROUP_OP_TYPES.contains(&op_type) {
        if !topic_is_private {
            let (topic_type, op_type) = names();
            return Err(ToolError::GroupOpInPublicTopic {
                topic_type,
                op_type,
            });
        }
        if op_files.schema.is_some() || op_files.validate_source.is_some() {
            let (topic_type, op_type) = names();
            return Err(ToolError::GroupOpRedefined {
                topic_type,
                op_type,
            });
        }
        OpRules::GroupManagement
    } else {
        let (Some(schema), Some(validate_source)) = (op_files.schema, op_files.validate_source)
        else {
            let (topic_type, op_type) = names();
            return Err(ToolError::IncompleteOpType {
                topic_type,
                op_type,
            });
        };
        let schema = compiled_schema(schema, format!("{folder}/{SCHEMA_FILE}"), problems);
        let validate = compiled_script(
            validate_source,
            "validate",
            format!("{folder}/{VALIDATE_FILE}"),
            problems,
        );
        let (Some(schema), Some(validate)) = (schema, validate) else {
            return Ok(None);
        };
        OpRules::DefinedByTool { schema, validate }
    };
    let notify = match op_files.notify_source {
        Some(source) => match compiled_script(
            source,
            "notify",
            format!("{folder}/{NOTIFY_FILE}"),
            problems,
        ) {
            Some(notify) => Some(notify),
            None => return Ok(None),
        },
        None => None,
    };
    Ok(Some(OpType { rules, notify }))
}

fn compiled_schema(json: Value, file: String, problems: &mut Vec<Problem>) -> Option<Schema> {
    Schema::compile(json)
        .map_err(|reason| {
            problems.push(Problem {
                file,
                kind: ProblemKind::InvalidSchema(reason),
            })
        })
        .ok()
}

fn compiled_script(
    source: String,
    function: &str,
    file: String,
    problems: &mut Vec<Problem>,
) -> Option<Script> {
    Script::compile(source, function)
        .map_err(|error| {
            problems.push(Problem {
                file,
                kind: error.into(),
            })
        })
        .ok()
}

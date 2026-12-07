use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::{GROUP_OP_TYPES, Manifest, OpRules, OpType, Tool, ToolError, TopicType};

pub const MANIFEST_PATH: &str = "manifest.json";
pub const TOPICS_DIR: &str = "topics/";
const TOPIC_CONFIG_FILE: &str = "topic.json";
const SCHEMA_FILE: &str = "schema.json";
const VALIDATE_FILE: &str = "validate.js";
const NOTIFY_FILE: &str = "notify.js";
const EPHEMERAL_DIR: &str = "ephemeral/";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TopicConfig {
    private: bool,
}

#[derive(Default)]
struct OpTypeFiles {
    schema: Option<Value>,
    validate_source: Option<String>,
    notify_source: Option<String>,
}

#[derive(Default)]
struct TopicTypeFiles {
    config: Option<TopicConfig>,
    op_types: BTreeMap<String, OpTypeFiles>,
    ephemeral_schemas: BTreeMap<String, Value>,
}

/// What a tool's files mean. Their paths are already known to be plain.
pub(crate) fn read(files: BTreeMap<String, Vec<u8>>) -> Result<Tool, ToolError> {
    {
        let manifest: Manifest = parse_json(&files, MANIFEST_PATH)?;
        if !files.contains_key(&manifest.icon) {
            return Err(ToolError::MissingIcon(manifest.icon));
        }

        let mut topic_types_files: BTreeMap<String, TopicTypeFiles> = BTreeMap::new();
        for path in files.keys() {
            let Some(inside_topics) = path.strip_prefix(TOPICS_DIR) else {
                continue;
            };
            sort_topic_file(&files, path, inside_topics, &mut topic_types_files)?;
        }

        let topic_types = topic_types_files
            .into_iter()
            .map(|(name, topic_files)| Ok((name.clone(), topic_type(&name, topic_files)?)))
            .collect::<Result<_, ToolError>>()?;

        Ok(Tool {
            manifest,
            topic_types,
            network_id: network_id(&files),
            files,
        })
    }
}

/// Only the files under `topics/` count: a tool whose look changes stays on
/// the same network, one whose rules change becomes another tool.
fn network_id(files: &BTreeMap<String, Vec<u8>>) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new();
    for (path, contents) in files {
        if !path.starts_with(TOPICS_DIR) {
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

fn sort_topic_file(
    files: &BTreeMap<String, Vec<u8>>,
    path: &str,
    inside_topics: &str,
    topic_types_files: &mut BTreeMap<String, TopicTypeFiles>,
) -> Result<(), ToolError> {
    let unexpected = || ToolError::UnexpectedTopicFile(path.to_string());
    let (topic_type, inside_topic) = inside_topics.split_once('/').ok_or_else(unexpected)?;
    require_name(topic_type)?;
    let topic_files = topic_types_files.entry(topic_type.to_string()).or_default();

    if inside_topic == TOPIC_CONFIG_FILE {
        topic_files.config = Some(parse_json(files, path)?);
        return Ok(());
    }

    if let Some(inside_ephemeral) = inside_topic.strip_prefix(EPHEMERAL_DIR) {
        let (message_type, file) = inside_ephemeral.split_once('/').ok_or_else(unexpected)?;
        if file != SCHEMA_FILE {
            return Err(unexpected());
        }
        require_name(message_type)?;
        topic_files
            .ephemeral_schemas
            .insert(message_type.to_string(), parse_json(files, path)?);
        return Ok(());
    }

    let (op_type, op_file) = inside_topic
        .strip_prefix("ops/")
        .and_then(|inside_ops| inside_ops.split_once('/'))
        .ok_or_else(unexpected)?;
    let op_files = op_type_files(topic_files, op_type)?;
    match op_file {
        SCHEMA_FILE => op_files.schema = Some(parse_json(files, path)?),
        VALIDATE_FILE => op_files.validate_source = Some(read_text(files, path)?),
        NOTIFY_FILE => op_files.notify_source = Some(read_text(files, path)?),
        _ => return Err(unexpected()),
    }
    Ok(())
}

fn op_type_files<'a>(
    topic_files: &'a mut TopicTypeFiles,
    op_type: &str,
) -> Result<&'a mut OpTypeFiles, ToolError> {
    require_name(op_type)?;
    Ok(topic_files.op_types.entry(op_type.to_string()).or_default())
}

fn topic_type(name: &str, topic_files: TopicTypeFiles) -> Result<TopicType, ToolError> {
    let config = topic_files
        .config
        .ok_or_else(|| ToolError::MissingFile(format!("{TOPICS_DIR}{name}/{TOPIC_CONFIG_FILE}")))?;
    let op_types = topic_files
        .op_types
        .into_iter()
        .map(|(op_name, op_files)| {
            let op_type = op_type(name, &op_name, config.private, op_files)?;
            Ok((op_name, op_type))
        })
        .collect::<Result<_, ToolError>>()?;
    Ok(TopicType {
        private: config.private,
        op_types,
        ephemeral_schemas: topic_files.ephemeral_schemas,
    })
}

fn op_type(
    topic_type: &str,
    op_type: &str,
    topic_is_private: bool,
    op_files: OpTypeFiles,
) -> Result<OpType, ToolError> {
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
        OpRules::DefinedByTool {
            schema,
            validate_source,
        }
    };
    Ok(OpType {
        rules,
        notify_source: op_files.notify_source,
    })
}

fn parse_json<T: serde::de::DeserializeOwned>(
    files: &BTreeMap<String, Vec<u8>>,
    path: &str,
) -> Result<T, ToolError> {
    let contents = files
        .get(path)
        .ok_or_else(|| ToolError::MissingFile(path.to_string()))?;
    serde_json::from_slice(contents).map_err(|error| ToolError::InvalidJson {
        path: path.to_string(),
        reason: error.to_string(),
    })
}

fn read_text(files: &BTreeMap<String, Vec<u8>>, path: &str) -> Result<String, ToolError> {
    String::from_utf8(files[path].clone()).map_err(|_| ToolError::NotUtf8(path.to_string()))
}

fn require_name(name: &str) -> Result<(), ToolError> {
    let usable = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if usable {
        Ok(())
    } else {
        Err(ToolError::InvalidName(name.to_string()))
    }
}

/// The same path must mean the same file on every phone, and must never point
/// outside the folder a tool lives in.
pub(crate) fn is_plain_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::{Manifest, Problem, ProblemKind, RulesHash};

pub const MANIFEST_PATH: &str = "manifest.json";
/// What the tool is from the day it is made; see `Genesis`.
pub const GENESIS_PATH: &str = "genesis.json";
pub const TOPICS_DIR: &str = "topics/";
/// Earlier rules of the tool, each in `history/<hash of its files>/topics/…`.
pub const HISTORY_DIR: &str = "history/";
pub(crate) const TOPIC_CONFIG_FILE: &str = "topic.json";
pub(crate) const SCHEMA_FILE: &str = "schema.json";
pub(crate) const VALIDATE_FILE: &str = "validate.js";
pub(crate) const NOTIFY_FILE: &str = "notify.js";
pub(crate) const EPHEMERAL_DIR: &str = "ephemeral/";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TopicConfig {
    pub(crate) private: bool,
}

#[derive(Default)]
pub(crate) struct OpTypeFiles {
    pub(crate) schema: Option<Value>,
    pub(crate) validate_source: Option<String>,
    pub(crate) notify_source: Option<String>,
}

#[derive(Default)]
pub(crate) struct TopicTypeFiles {
    pub(crate) config: Option<TopicConfig>,
    pub(crate) op_types: BTreeMap<String, OpTypeFiles>,
    pub(crate) ephemeral_schemas: BTreeMap<String, Value>,
}

/// The manifest, and each topic type's files sorted by what they are; what
/// can't be read or doesn't belong goes into `problems`.
pub(crate) fn sort(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> (Option<Manifest>, BTreeMap<String, TopicTypeFiles>) {
    let manifest = match parse_json::<Manifest>(files, MANIFEST_PATH) {
        Ok(manifest) => Some(manifest),
        Err(kind) => {
            problems.push(Problem::new(MANIFEST_PATH, kind));
            None
        }
    };
    if let Some(manifest) = &manifest
        && !files.contains_key(&manifest.icon)
    {
        problems.push(Problem::new(
            MANIFEST_PATH,
            ProblemKind::MissingIcon(manifest.icon.clone()),
        ));
    }
    (manifest, sort_topics(files, "", problems))
}

/// Whether the text is a hash as tools write them: 64 lowercase hex digits.
pub(crate) fn is_hash(text: &str) -> bool {
    is_hex(text, 64)
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The tool's genesis, if its files have one: who made it, a nonce and the
/// rules it began with, all as lowercase hex.
pub(crate) fn genesis(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> Option<crate::Genesis> {
    if !files.contains_key(GENESIS_PATH) {
        return None;
    }
    let written = match parse_json::<WrittenGenesis>(files, GENESIS_PATH) {
        Ok(written) => written,
        Err(kind) => {
            problems.push(Problem::new(GENESIS_PATH, kind));
            return None;
        }
    };
    let genesis = (is_hash(&written.author) && is_hex(&written.nonce, 32))
        .then(|| {
            Some(crate::Genesis {
                rules: written.rules.parse().ok()?,
                cloned_from: match written.cloned_from {
                    Some(network) => Some(network.parse().ok()?),
                    None => None,
                },
                author: written.author,
                nonce: written.nonce,
            })
        })
        .flatten();
    if genesis.is_none() {
        problems.push(Problem::new(GENESIS_PATH, ProblemKind::InvalidGenesis));
    }
    genesis
}

/// `genesis.json` as it is written, so that well-formed JSON with something
/// that is not hex in it is an invalid genesis rather than invalid JSON.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WrittenGenesis {
    author: String,
    nonce: String,
    rules: String,
    #[serde(default)]
    cloned_from: Option<String>,
}

/// Each topic type's files under `topics/`, sorted by what they are. Problems
/// name their file with `prefix` in front, for rules kept under `history/`.
pub(crate) fn sort_topics(
    files: &BTreeMap<String, Vec<u8>>,
    prefix: &str,
    problems: &mut Vec<Problem>,
) -> BTreeMap<String, TopicTypeFiles> {
    let mut topic_types_files: BTreeMap<String, TopicTypeFiles> = BTreeMap::new();
    for path in files.keys() {
        let Some(inside_topics) = path.strip_prefix(TOPICS_DIR) else {
            continue;
        };
        if let Err(kind) = sort_topic_file(files, path, inside_topics, &mut topic_types_files) {
            problems.push(Problem::new(format!("{prefix}{path}"), kind));
        }
    }
    topic_types_files
}

/// The earlier rules a bundle carries: for each `history/<hash>/`, its files
/// with that prefix taken off. What else is under `history/` is a problem.
pub(crate) fn history(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> BTreeMap<RulesHash, BTreeMap<String, Vec<u8>>> {
    let mut history: BTreeMap<RulesHash, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
    for (path, contents) in files {
        let Some(inside) = path.strip_prefix(HISTORY_DIR) else {
            continue;
        };
        match inside.split_once('/') {
            Some((hash, rest))
                if rest.starts_with(TOPICS_DIR)
                    && let Ok(hash) = hash.parse() =>
            {
                history
                    .entry(hash)
                    .or_default()
                    .insert(rest.to_string(), contents.clone());
            }
            _ => problems.push(Problem::new(path, ProblemKind::UnexpectedHistoryFile)),
        }
    }
    history
}

/// Only the files under `topics/` count: a tool whose look changes keeps its
/// rules.
pub(crate) fn rules_hash(files: &BTreeMap<String, Vec<u8>>) -> RulesHash {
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
    hasher.finalize().into()
}

fn sort_topic_file(
    files: &BTreeMap<String, Vec<u8>>,
    path: &str,
    inside_topics: &str,
    topic_types_files: &mut BTreeMap<String, TopicTypeFiles>,
) -> Result<(), ProblemKind> {
    let (topic_type, inside_topic) = inside_topics
        .split_once('/')
        .ok_or(ProblemKind::UnexpectedFile)?;
    require_name(topic_type)?;
    let topic_files = topic_types_files.entry(topic_type.to_string()).or_default();

    if inside_topic == TOPIC_CONFIG_FILE {
        topic_files.config = Some(parse_json(files, path)?);
        return Ok(());
    }

    if let Some(inside_ephemeral) = inside_topic.strip_prefix(EPHEMERAL_DIR) {
        let (message_type, file) = inside_ephemeral
            .split_once('/')
            .ok_or(ProblemKind::UnexpectedFile)?;
        if file != SCHEMA_FILE {
            return Err(ProblemKind::UnexpectedFile);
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
        .ok_or(ProblemKind::UnexpectedFile)?;
    require_name(op_type)?;
    let op_files = topic_files.op_types.entry(op_type.to_string()).or_default();
    match op_file {
        SCHEMA_FILE => op_files.schema = Some(parse_json(files, path)?),
        VALIDATE_FILE => op_files.validate_source = Some(read_text(files, path)?),
        NOTIFY_FILE => op_files.notify_source = Some(read_text(files, path)?),
        _ => return Err(ProblemKind::UnexpectedFile),
    }
    Ok(())
}

pub(crate) fn parse_json<T: serde::de::DeserializeOwned>(
    files: &BTreeMap<String, Vec<u8>>,
    path: &str,
) -> Result<T, ProblemKind> {
    let contents = files.get(path).ok_or(ProblemKind::MissingFile)?;
    serde_json::from_slice(contents).map_err(|error| ProblemKind::InvalidJson(error.to_string()))
}

fn read_text(files: &BTreeMap<String, Vec<u8>>, path: &str) -> Result<String, ProblemKind> {
    String::from_utf8(files[path].clone()).map_err(|_| ProblemKind::NotUtf8)
}

fn require_name(name: &str) -> Result<(), ProblemKind> {
    let usable = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if usable {
        Ok(())
    } else {
        Err(ProblemKind::InvalidName(name.to_string()))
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

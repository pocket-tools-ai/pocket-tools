use std::{collections::BTreeMap, sync::LazyLock};

use serde::Deserialize;
use serde_json::Value;

use super::parts::rules_hash;
use crate::{Manifest, Name, Problem, ProblemKind, RulesHash};

/// What judges operations, the same for everyone who has the tool.
pub const RULES_DIR: &str = "rules/";
/// What the person sees, and what goes with it.
pub const VIEW_DIR: &str = "view/";
/// What other tools may ask this one.
pub const MCP_DIR: &str = "mcp/";
/// The files the tool's page is made of: what its frame can load.
pub const UI_DIR: &str = "view/ui/";
const NOTIFICATIONS_DIR: &str = "view/notifications/";
/// How the tool is built, for whoever changes it next.
pub const AGENTS_PATH: &str = "view/AGENTS.md";
// Not among the rules, though it is about them: a tool that says more of
// what it means still has the same ones.
pub const SCENARIOS_PATH: &str = "view/scenarios.json";
pub const MANIFEST_PATH: &str = "view/ui/manifest.json";
/// What the tool is from the day it is made; see `Genesis`.
pub const GENESIS_PATH: &str = "genesis.json";
/// Inside a set of rules.
pub(crate) const TOPICS_DIR: &str = "topics/";
/// Earlier rules of the tool, each in `history/<hash of its files>/topics/…`.
pub const HISTORY_DIR: &str = "history/";

/// Whatever a version's files say here, the app puts its own in.
pub fn is_kept_by_the_app(path: &str) -> bool {
    path == GENESIS_PATH || path.starts_with(HISTORY_DIR)
}

pub(crate) const TOPIC_CONFIG_FILE: &str = "topic.json";
pub(crate) const SCHEMA_FILE: &str = "schema.json";
pub(crate) const VALIDATE_FILE: &str = "validate.js";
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
}

#[derive(Default)]
pub(crate) struct TopicTypeFiles {
    pub(crate) config: Option<TopicConfig>,
    pub(crate) op_types: BTreeMap<Name, OpTypeFiles>,
    pub(crate) ephemeral_schemas: BTreeMap<Name, Value>,
}

/// The manifest, if it can be read; what can't, or has no icon, goes into
/// `problems`.
pub(crate) fn manifest(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> Option<Manifest> {
    let manifest = match parse_json::<Manifest>(files, MANIFEST_PATH) {
        Ok(manifest) => manifest,
        Err(kind) => {
            problems.push(Problem::new(MANIFEST_PATH, kind));
            return None;
        }
    };
    if !files.contains_key(&format!("{UI_DIR}{}", manifest.icon)) {
        problems.push(Problem::new(
            MANIFEST_PATH,
            ProblemKind::MissingIcon(manifest.icon.clone()),
        ));
    }
    Some(manifest)
}

/// Whether a tool has a place for the file. What is under `rules/topics/`,
/// `view/notifications/` and `history/` is looked at apart, file by file.
fn has_a_place(path: &str) -> bool {
    path == GENESIS_PATH
        || path == AGENTS_PATH
        || path == SCENARIOS_PATH
        || [UI_DIR, NOTIFICATIONS_DIR, HISTORY_DIR]
            .iter()
            .any(|dir| path.starts_with(dir))
        || path
            .strip_prefix(RULES_DIR)
            .is_some_and(|inside| inside.starts_with(TOPICS_DIR))
}

pub(crate) fn misplaced(files: &BTreeMap<String, Vec<u8>>) -> impl Iterator<Item = Problem> {
    files
        .keys()
        .filter(|path| !has_a_place(path))
        .map(|path| Problem::new(path, ProblemKind::UnexpectedFile))
}

/// The files of today's rules, by their paths inside `rules/`.
pub(crate) fn rules_files(files: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    files
        .iter()
        .filter_map(|(path, contents)| {
            Some((path.strip_prefix(RULES_DIR)?.to_string(), contents.clone()))
        })
        .collect()
}

/// Each topic type's files in a set of rules, sorted by what they are.
/// Problems name their file with `prefix`, the folder the rules are in, in
/// front.
pub(crate) fn sort_topics(
    rules: &BTreeMap<String, Vec<u8>>,
    prefix: &str,
    problems: &mut Vec<Problem>,
) -> BTreeMap<Name, TopicTypeFiles> {
    let mut topic_types_files: BTreeMap<Name, TopicTypeFiles> = BTreeMap::new();
    for path in rules.keys() {
        let Some(inside_topics) = path.strip_prefix(TOPICS_DIR) else {
            continue;
        };
        if let Err(kind) = sort_topic_file(rules, path, inside_topics, &mut topic_types_files) {
            problems.push(Problem::new(format!("{prefix}{path}"), kind));
        }
    }
    topic_types_files
}

/// What shows an operation as a notification: the script's source and which
/// operations it is for.
pub(crate) struct NotificationFile {
    pub(crate) path: String,
    pub(crate) topic_type: Name,
    pub(crate) op_type: Name,
    pub(crate) source: String,
}

/// Every `view/notifications/<topic type>/<operation type>.js`.
pub(crate) fn notifications(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> Vec<NotificationFile> {
    let read = |path: &str, inside: &str| {
        let (topic_type, op_type) = inside
            .strip_suffix(".js")
            .and_then(|named| named.split_once('/'))
            .ok_or(ProblemKind::UnexpectedFile)?;
        Ok(NotificationFile {
            path: path.to_string(),
            topic_type: Name::parse(topic_type)?,
            op_type: Name::parse(op_type)?,
            source: read_text(files, path)?,
        })
    };
    let mut notifications = Vec::new();
    for path in files.keys() {
        let Some(inside) = path.strip_prefix(NOTIFICATIONS_DIR) else {
            continue;
        };
        match read(path, inside) {
            Ok(notification) => notifications.push(notification),
            Err(kind) => problems.push(Problem::new(path, kind)),
        }
    }
    notifications
}

impl RulesHash {
    /// The rules of a tool with no topic type, which nothing can be
    /// written under.
    pub fn of_no_files() -> Self {
        static OF_NO_FILES: LazyLock<RulesHash> = LazyLock::new(|| rules_hash(&BTreeMap::new()));
        *OF_NO_FILES
    }
}

fn sort_topic_file(
    files: &BTreeMap<String, Vec<u8>>,
    path: &str,
    inside_topics: &str,
    topic_types_files: &mut BTreeMap<Name, TopicTypeFiles>,
) -> Result<(), ProblemKind> {
    let (topic_type, inside_topic) = inside_topics
        .split_once('/')
        .ok_or(ProblemKind::UnexpectedFile)?;
    let topic_files = topic_types_files
        .entry(Name::parse(topic_type)?)
        .or_default();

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
        let message_type = Name::parse(message_type)?;
        topic_files
            .ephemeral_schemas
            .insert(message_type, parse_json(files, path)?);
        return Ok(());
    }

    let (op_type, op_file) = inside_topic
        .strip_prefix("ops/")
        .and_then(|inside_ops| inside_ops.split_once('/'))
        .ok_or(ProblemKind::UnexpectedFile)?;
    let op_files = topic_files
        .op_types
        .entry(Name::parse(op_type)?)
        .or_default();
    match op_file {
        SCHEMA_FILE => op_files.schema = Some(parse_json(files, path)?),
        VALIDATE_FILE => op_files.validate_source = Some(read_text(files, path)?),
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

/// The same path must mean the same file on every phone, and must never point
/// outside the folder a tool lives in.
pub fn is_plain_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

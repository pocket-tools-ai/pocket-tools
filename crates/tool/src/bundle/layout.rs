use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

use serde::Deserialize;
use serde_json::Value;

use crate::{Icon, Manifest, Name, Problem, ProblemKind, RulesHash, ToolLanguage, tool_name};

const UI_DIR: &str = "ui/";
const NOTIFICATIONS_DIR: &str = "notifications/";
const TRANSLATIONS_DIR: &str = "translations/";
pub const MANIFEST_PATH: &str = "manifest.json";
const AGENTS_PATH: &str = "AGENTS.md";
const README_PATH: &str = "README.md";
// Not under `rules/`: changing it leaves the rules the same.
pub(crate) const SCENARIOS_PATH: &str = "scenarios.json";

pub(crate) const RULES_DIR: &str = "rules/";
pub(crate) const QUERIES_DIR: &str = "queries/";
pub(crate) const MUTATIONS_DIR: &str = "mutations/";
/// Inside the folder of a query or a mutation: the definitions of what it calls
/// in other tools.
pub(crate) const EXTERNAL_QUERIES_DIR: &str = "external-queries/";
pub(crate) const EXTERNAL_MUTATIONS_DIR: &str = "external-mutations/";
pub const GENESIS_PATH: &str = "genesis.json";
pub(crate) const TOPICS_DIR: &str = "topics/";
/// Holds earlier rules, as `<hash of their files>/topics/…`.
pub const HISTORY_DIR: &str = "history/";

pub fn ui_path(path: &str) -> String {
    format!("{UI_DIR}{path}")
}

pub fn is_written_only_by_the_app(path: &str) -> bool {
    path == GENESIS_PATH || path.starts_with(HISTORY_DIR)
}

pub fn is_a_rule(path: &str) -> bool {
    path.starts_with(RULES_DIR)
}

pub(crate) const TOPIC_CONFIG_FILE: &str = "topic.json";
pub(crate) const SCHEMA_FILE: &str = "schema.json";
pub(crate) const VALIDATE_FILE: &str = "validate.js";
pub(crate) const EPHEMERAL_DIR: &str = "ephemeral/";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TopicConfig {
    // TODO: drop the old name once `genesis.json` names a group of authors, as
    // no tool made before then goes on working.
    #[serde(alias = "private")]
    pub(crate) group: bool,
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

pub(crate) fn read_manifest(files: &BTreeMap<String, Vec<u8>>) -> Result<Manifest, ProblemKind> {
    #[cfg(feature = "later-app")]
    if let Ok(refused) = std::env::var("FIELD_A_LATER_APP_REFUSES")
        && parse_json::<Value>(files, MANIFEST_PATH)?
            .get(&refused)
            .is_some()
    {
        return Err(ProblemKind::InvalidJson(format!(
            "unknown field `{refused}`"
        )));
    }
    parse_json(files, MANIFEST_PATH)
}

pub(crate) fn manifest(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> Option<Manifest> {
    let read = read_manifest(files);
    let named = read.and_then(|manifest| {
        let is_a_name = tool_name(&manifest.name).as_ref() == Some(&manifest.name);
        is_a_name.then_some(manifest).ok_or(ProblemKind::NotAName)
    });
    named
        .map_err(|kind| problems.push(Problem::new(MANIFEST_PATH, kind)))
        .ok()
}

pub(crate) fn icon(
    files: &BTreeMap<String, Vec<u8>>,
    manifest: &Manifest,
    problems: &mut Vec<Problem>,
) -> Option<Icon> {
    let named = &manifest.icon;
    let Some(svg) = files.get(named).filter(|_| !named.contains('/')) else {
        let missing = ProblemKind::MissingIcon(named.clone());
        problems.push(Problem::new(MANIFEST_PATH, missing));
        return None;
    };
    Icon::read(svg)
        .map_err(|kind| problems.push(Problem::new(named, kind)))
        .ok()
}

/// Files inside these folders are checked by whatever reads each folder.
fn has_a_place(path: &str, manifest: &Manifest) -> bool {
    path == GENESIS_PATH
        || path == MANIFEST_PATH
        || path == manifest.icon
        || path == AGENTS_PATH
        || path == README_PATH
        || path == SCENARIOS_PATH
        || [
            UI_DIR,
            NOTIFICATIONS_DIR,
            TRANSLATIONS_DIR,
            QUERIES_DIR,
            MUTATIONS_DIR,
            HISTORY_DIR,
        ]
        .iter()
        .any(|dir| path.starts_with(dir))
        || path
            .strip_prefix(RULES_DIR)
            .is_some_and(|inside| inside.starts_with(TOPICS_DIR))
}

pub(crate) fn misplaced(
    files: &BTreeMap<String, Vec<u8>>,
    manifest: &Manifest,
) -> impl Iterator<Item = Problem> {
    files
        .keys()
        .filter(move |path| !has_a_place(path, manifest))
        .map(|path| Problem::new(path, ProblemKind::UnexpectedFile))
}

pub(crate) fn rules_files(files: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, Vec<u8>> {
    files
        .iter()
        .filter_map(|(path, contents)| {
            Some((path.strip_prefix(RULES_DIR)?.to_string(), contents.clone()))
        })
        .collect()
}

pub(crate) fn rules_hash(rules: &BTreeMap<String, Vec<u8>>) -> RulesHash {
    let mut hasher = blake3::Hasher::new();
    for (path, contents) in rules {
        // Length prefixes keep ("ab", "c") and ("a", "bc") apart.
        hasher.update(&(path.len() as u64).to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update(&(contents.len() as u64).to_le_bytes());
        hasher.update(contents);
    }
    hasher.finalize().into()
}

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

pub(crate) struct NotificationFile {
    pub(crate) path: String,
    pub(crate) topic_type: Name,
    pub(crate) op_type: Name,
    pub(crate) source: String,
}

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

#[derive(Default)]
pub(crate) struct QueryOrMutationFiles {
    pub(crate) definition: Option<Value>,
    pub(crate) source: Option<String>,
    pub(crate) external_queries: BTreeMap<Name, Value>,
    pub(crate) external_mutations: BTreeMap<Name, Value>,
}

pub(crate) const DEFINITION_FILE: &str = "definition.json";
pub(crate) const CODE_FILE: &str = "index.js";

/// Those in `queries/` or in `mutations/`.
pub(crate) fn queries_or_mutations(
    dir: &str,
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> BTreeMap<Name, QueryOrMutationFiles> {
    let mut found: BTreeMap<Name, QueryOrMutationFiles> = BTreeMap::new();
    let mut sort = |path: &str, inside: &str| {
        let (name, file) = inside.split_once('/').ok_or(ProblemKind::UnexpectedFile)?;
        let name = Name::parse(name)?;
        let has_a_place = [DEFINITION_FILE, CODE_FILE].contains(&file)
            || [EXTERNAL_QUERIES_DIR, EXTERNAL_MUTATIONS_DIR]
                .iter()
                .any(|dir| file.starts_with(dir));
        if !has_a_place {
            return Err(ProblemKind::UnexpectedFile);
        }
        let own = found.entry(name).or_default();
        if file == DEFINITION_FILE {
            own.definition = Some(parse_json(files, path)?);
        } else if file == CODE_FILE {
            own.source = Some(read_text(files, path)?);
        } else if let Some(external) = file.strip_prefix(EXTERNAL_QUERIES_DIR) {
            let name = name_of_external_definition(external)?;
            own.external_queries.insert(name, parse_json(files, path)?);
        } else if let Some(external) = file.strip_prefix(EXTERNAL_MUTATIONS_DIR) {
            let name = name_of_external_definition(external)?;
            own.external_mutations
                .insert(name, parse_json(files, path)?);
        }
        Ok(())
    };
    for path in files.keys() {
        if let Some(inside) = path.strip_prefix(dir)
            && let Err(kind) = sort(path, inside)
        {
            problems.push(Problem::new(path, kind));
        }
    }
    found
}

fn name_of_external_definition(file: &str) -> Result<Name, ProblemKind> {
    Name::parse(
        file.strip_suffix(".json")
            .ok_or(ProblemKind::UnexpectedFile)?,
    )
}

/// Of what the tool exports and of what it calls in others: the person is asked
/// about them.
pub(crate) fn names_with_a_title(
    files: &BTreeMap<String, Vec<u8>>,
    manifest: &Manifest,
) -> BTreeSet<Name> {
    let name_of = |path: &str| {
        let (inside, exported) = [
            (QUERIES_DIR, &manifest.exported_queries),
            (MUTATIONS_DIR, &manifest.exported_mutations),
        ]
        .into_iter()
        .find_map(|(dir, exported)| Some((path.strip_prefix(dir)?, exported)))?;
        let (name, file) = inside.split_once('/')?;
        if file == DEFINITION_FILE {
            return exported.contains(name).then(|| name.to_string());
        }
        let external = [EXTERNAL_QUERIES_DIR, EXTERNAL_MUTATIONS_DIR]
            .iter()
            .find_map(|dir| file.strip_prefix(dir))?;
        external.strip_suffix(".json").map(str::to_string)
    };
    files
        .keys()
        .filter_map(|path| Name::parse(&name_of(path)?).ok())
        .collect()
}

pub(crate) fn is_code(path: &str) -> bool {
    path.ends_with(".js")
        && [UI_DIR, NOTIFICATIONS_DIR, QUERIES_DIR, MUTATIONS_DIR]
            .iter()
            .any(|dir| path.starts_with(dir))
}

pub fn is_a_translation(path: &str) -> bool {
    path.starts_with(TRANSLATIONS_DIR)
}

pub fn translation_path(language: &ToolLanguage) -> String {
    format!("{TRANSLATIONS_DIR}{language}.json")
}

pub(crate) fn translation_languages(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> BTreeSet<ToolLanguage> {
    let mut languages = BTreeSet::new();
    for path in files.keys() {
        let Some(inside) = path.strip_prefix(TRANSLATIONS_DIR) else {
            continue;
        };
        let language = inside
            .strip_suffix(".json")
            .ok_or(ProblemKind::UnexpectedFile)
            .and_then(|language| {
                language
                    .parse::<ToolLanguage>()
                    .map_err(|error| ProblemKind::InvalidLanguage(error.to_string()))
            });
        match language {
            Ok(language) => {
                languages.insert(language);
            }
            Err(kind) => problems.push(Problem::new(path, kind)),
        }
    }
    languages
}

impl RulesHash {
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

/// No `\`: a path must name the same file on every system.
pub fn is_plain_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

//! A tool's files come in three parts, each an iroh-blobs collection of its
//! own, so each has a hash it can be fetched by and told apart by: the rules
//! everyone shares, the view, and what other tools may ask it (`mcp`). The
//! bundle is one more collection on top, that names them, the tool's genesis
//! and each set of rules it had before.

use std::collections::BTreeMap;

use iroh_blobs::{Hash, format::collection::Collection};
use serde::{Deserialize, Serialize};

use super::{
    ToolBundle,
    layout::{HISTORY_DIR, MCP_DIR, RULES_DIR, VIEW_DIR},
};
use crate::{BundleHash, McpHash, RulesHash, ViewHash};

/// The hash of each part of a tool's version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolParts {
    pub rules: RulesHash,
    pub view: ViewHash,
    pub mcp: McpHash,
}

/// What the bundle's own collection names: a file, or a collection of files
/// by their paths inside it.
#[derive(Debug, PartialEq, Eq)]
pub enum BundleEntry<'a> {
    File(&'a [u8]),
    Collection(BTreeMap<&'a str, &'a [u8]>),
}

const PARTS: [&str; 3] = [RULES_DIR, VIEW_DIR, MCP_DIR];

fn name_of(dir: &'static str) -> &'static str {
    dir.trim_end_matches('/')
}

/// Whether what a bundle's own collection names so is a collection, rather
/// than a file: a part, or a set of rules the tool had before.
pub fn is_a_collection(name: &str) -> bool {
    PARTS.iter().any(|part| name_of(part) == name)
        || name
            .strip_prefix(HISTORY_DIR)
            .is_some_and(|rules| rules.parse::<RulesHash>().is_ok())
}

/// The collection a file is in and its path inside it, if it is in one.
pub fn in_its_collection(path: &str) -> Option<(&str, &str)> {
    path.match_indices('/')
        .map(|(at, _)| (&path[..at], &path[at + 1..]))
        .find(|(name, _)| is_a_collection(name))
}

fn collection_hash<'a>(named: impl IntoIterator<Item = (&'a str, Hash)>) -> Hash {
    let collection: Collection = named
        .into_iter()
        .map(|(name, hash)| (name.to_string(), hash))
        .collect();
    let root = collection
        .to_blobs()
        .last()
        .expect("a collection always has its root");
    Hash::new(&root)
}

fn hash_of_files<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Hash {
    collection_hash(
        files
            .into_iter()
            .map(|(path, contents)| (path, Hash::new(contents))),
    )
}

/// The hash of a set of rules, from its files by their paths inside it.
pub(crate) fn rules_hash(rules: &BTreeMap<String, Vec<u8>>) -> RulesHash {
    let files = rules
        .iter()
        .map(|(path, contents)| (path.as_str(), contents.as_slice()));
    RulesHash::from(*hash_of_files(files).as_bytes())
}

impl ToolBundle {
    /// What the bundle's own collection names, by name. The three parts are
    /// always there, with no files where the tool has none.
    pub fn entries(&self) -> BTreeMap<&str, BundleEntry<'_>> {
        let mut entries: BTreeMap<&str, BundleEntry> = PARTS
            .into_iter()
            .map(|part| (name_of(part), BundleEntry::Collection(BTreeMap::new())))
            .collect();
        for (path, contents) in &self.files {
            let Some((name, inside)) = in_its_collection(path) else {
                entries.insert(path, BundleEntry::File(contents));
                continue;
            };
            let entry = entries
                .entry(name)
                .or_insert_with(|| BundleEntry::Collection(BTreeMap::new()));
            if let BundleEntry::Collection(files) = entry {
                files.insert(inside, contents);
            }
        }
        entries
    }

    fn hash_of_part(&self, part: &str) -> [u8; 32] {
        let files = self
            .files
            .iter()
            .filter_map(|(path, contents)| Some((path.strip_prefix(part)?, contents.as_slice())));
        *hash_of_files(files).as_bytes()
    }

    pub fn parts(&self) -> ToolParts {
        ToolParts {
            rules: self.hash_of_part(RULES_DIR).into(),
            view: self.hash_of_part(VIEW_DIR).into(),
            mcp: self.hash_of_part(MCP_DIR).into(),
        }
    }

    /// Names these files: the hash of the bundle's own collection, as a
    /// device's blob store keeps it.
    pub fn hash(&self) -> BundleHash {
        let entries = self.entries();
        let named = entries.iter().map(|(name, entry)| {
            let hash = match entry {
                BundleEntry::File(contents) => Hash::new(contents),
                BundleEntry::Collection(files) => {
                    hash_of_files(files.iter().map(|(path, contents)| (*path, *contents)))
                }
            };
            (*name, hash)
        });
        BundleHash::from(*collection_hash(named).as_bytes())
    }
}

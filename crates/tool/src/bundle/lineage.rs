use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    ToolBundle,
    layout::{self, GENESIS_PATH, HISTORY_DIR, RULES_DIR, TOPICS_DIR, parse_json},
};
use crate::{Author, GenesisNonce, Problem, ProblemKind, RulesHash, Tool, ToolId};

/// What a tool is from the day it is made, and never changes: the contents
/// of its `genesis.json`, which every version's bundle carries as it was
/// first written. The tool is named after it: its network is the hash of
/// what it says. Files without one are not a tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Genesis {
    /// Who made the tool. Only the author publishes its versions.
    pub author: Author,
    pub nonce: GenesisNonce,
    /// The rules the tool began with: its first version has them, so a
    /// tool's network can only begin one way.
    pub rules: RulesHash,
}

impl Genesis {
    // Named after what the genesis says, not how its file spells it: the
    // same genesis written with other spaces is the same tool, in the same
    // network, and every part has a fixed length, so none runs into the
    // next.
    pub fn tool_id(&self) -> ToolId {
        let mut hasher = blake3::Hasher::new();
        hasher.update(self.author.as_bytes());
        hasher.update(self.nonce.as_bytes());
        hasher.update(self.rules.as_bytes());
        hasher.finalize().into()
    }
}

impl ToolBundle {
    /// Whether someone made a tool of these files. Without a genesis they
    /// are nobody's: whoever wants a tool of them makes it theirs.
    pub fn has_genesis(&self) -> bool {
        self.files.contains_key(layout::GENESIS_PATH)
    }

    /// The same files as a tool `author` makes now: what turns files that
    /// are nobody's, or a clone of someone's, into the bundle a tool begins
    /// as, by writing its genesis. It begins with none of the past the files
    /// carried, since its data starts empty. `nonce` tells it apart from
    /// another the same author makes with the same rules.
    pub fn with_genesis_of(mut self, author: Author, nonce: GenesisNonce) -> Self {
        self.files.retain(|path, _| !path.starts_with(HISTORY_DIR));
        let genesis = Genesis {
            author,
            nonce,
            rules: self.rules_hash(),
        };
        let written = serde_json::to_string_pretty(&genesis).expect("a genesis is plain JSON");
        self.files.insert(
            layout::GENESIS_PATH.to_string(),
            format!("{written}\n").into_bytes(),
        );
        self
    }

    /// For whoever compiles files nobody made a tool of, to check them or
    /// to test with them: the same made-up tool each time.
    pub fn made_by_fictional_author(self, name: &str) -> Self {
        self.with_genesis_of(Author::fictional(name), GenesisNonce::from([0; 16]))
    }

    /// These files as the version of the tool that comes after `previous`:
    /// the same genesis, byte for byte, whatever these files said, and every
    /// earlier rule set kept under `history/`, `previous`'s own too if these
    /// files change the rules. Whatever these files had under `history/` is
    /// replaced: the past is not theirs to write.
    pub fn as_version_after(mut self, previous: &Tool) -> Self {
        self.files.retain(|path, _| !path.starts_with(HISTORY_DIR));
        self.files.insert(
            layout::GENESIS_PATH.to_string(),
            previous.bundle().files()[layout::GENESIS_PATH].clone(),
        );
        let rules = self.rules_hash();
        let previous_rules = previous.rules_hash();
        for (path, contents) in previous.bundle().files() {
            if path.starts_with(HISTORY_DIR) {
                self.files.insert(path.clone(), contents.clone());
            } else if let Some(inside) = path.strip_prefix(RULES_DIR)
                && rules != previous_rules
            {
                self.files.insert(
                    format!("{HISTORY_DIR}{previous_rules}/{inside}"),
                    contents.clone(),
                );
            }
        }
        self
    }
}

/// The tool's genesis: who made it, a nonce and the rules it began with,
/// all as lowercase hex. Files without one are a problem like one that
/// can't be read.
pub(crate) fn genesis(
    files: &BTreeMap<String, Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> Option<Genesis> {
    if !files.contains_key(GENESIS_PATH) {
        problems.push(Problem::new(GENESIS_PATH, ProblemKind::NobodysFiles));
        return None;
    }
    let written = match parse_json::<WrittenGenesis>(files, GENESIS_PATH) {
        Ok(written) => written,
        Err(kind) => {
            problems.push(Problem::new(GENESIS_PATH, kind));
            return None;
        }
    };
    let genesis = written.read();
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
}

impl WrittenGenesis {
    fn read(&self) -> Option<Genesis> {
        Some(Genesis {
            author: self.author.parse().ok()?,
            nonce: self.nonce.parse().ok()?,
            rules: self.rules.parse().ok()?,
        })
    }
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

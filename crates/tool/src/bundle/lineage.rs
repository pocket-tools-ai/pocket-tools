use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    ToolBundle,
    layout::{self, GENESIS_PATH, HISTORY_DIR, RULES_DIR, TOPICS_DIR, parse_json},
};
use crate::{Author, GenesisNonce, Problem, ProblemKind, RulesHash, Tool, ToolId};

/// The same in every version of a tool, which is named after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Genesis {
    pub author: Author,
    pub nonce: GenesisNonce,
    /// Those of the first version.
    pub rules: RulesHash,
}

impl Genesis {
    // From the fields, not the file's text, whose spacing must not matter. Each
    // has a fixed length, so none runs into the next.
    pub fn tool_id(&self) -> ToolId {
        let mut hasher = blake3::Hasher::new();
        hasher.update(self.author.as_bytes());
        hasher.update(self.nonce.as_bytes());
        hasher.update(self.rules.as_bytes());
        hasher.finalize().into()
    }
}

impl ToolBundle {
    pub fn has_genesis(&self) -> bool {
        self.files.contains_key(layout::GENESIS_PATH)
    }

    /// `None` without a genesis, or one that can't be read.
    pub fn author(&self) -> Option<Author> {
        let genesis = self.files.get(layout::GENESIS_PATH)?;
        let genesis: Genesis = serde_json::from_slice(genesis).ok()?;
        Some(genesis.author)
    }

    pub fn without_owner(mut self) -> Self {
        self.files
            .retain(|path, _| !layout::is_written_only_by_the_app(path));
        self
    }

    /// Drops the history: a new tool has no data written under earlier rules.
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

    pub fn made_by_fictional_author(self, name: &str) -> Self {
        self.with_genesis_of(Author::fictional(name), GenesisNonce::from([0; 16]))
    }

    /// Genesis and history come from `previous`, whatever these files say: the
    /// past is not theirs to write.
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

/// Strings, so that what is not hex is an invalid genesis, not invalid JSON.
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

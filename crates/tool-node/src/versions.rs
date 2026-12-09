//! A tool's versions: what its author publishes in the topic every tool has
//! for them. Each pins a bundle by its hash and states the hash of that
//! bundle's rules files. Every other operation names the rules it was
//! written under, and is judged by them once a version has them.
//!
//! The rules of this topic are the app's own, the same for every tool and
//! every version of it: only the author writes here.

use serde::{Deserialize, Serialize};
use tool::{Tool, VERSIONS_TOPIC_TYPE};

use crate::{Database, DatabaseError, Op, Topic};

/// The one operation type of the versions topic.
pub const VERSION_OP_TYPE: &str = "version";

/// A version of the tool, as its author published it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    /// The hash of the operation that published it.
    #[serde(skip)]
    pub hash: String,
    /// The hash of the bundle's zip.
    pub bundle: String,
    /// The hash of the bundle's rules files.
    pub rules: String,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum VersionRejection {
    #[error("this tool is nobody's yet, so nobody can publish versions of it")]
    NoAuthor,
    #[error("only the tool's author publishes its versions")]
    NotTheAuthor,
    #[error("the versions topic only takes versions")]
    NotAVersion,
    #[error("it does not name a bundle and its rules by their hashes")]
    Malformed,
    #[error("a tool's first version is the bundle it began as, and this is another")]
    NotTheOriginal,
    #[error(
        "these rules were the tool's before and were replaced: they can't come back as they were"
    )]
    RulesCameBack,
}

fn is_hash(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The topic of the tool's versions.
pub fn versions_topic(tool: &Tool) -> Topic {
    Topic {
        id: tool.versions_topic_id(),
        topic_type: VERSIONS_TOPIC_TYPE.to_string(),
        key: String::new(),
    }
}

/// The app's rules for the versions topic, for the operation at `seq` in its
/// author's log. A tool's network is named after the bundle it began as, and
/// its versions begin with that bundle: the first one must pin it, and none
/// stands without the one before it. So not even the author can begin
/// another tool in the network of this one. And rules never come back once
/// replaced: each set has one place in the tool's past, which is how the
/// rules an operation names say when it was written.
pub fn check(
    database: &Database,
    tool: &Tool,
    seq: u64,
    op: &Op,
) -> Result<Result<(), VersionRejection>, DatabaseError> {
    let Some(identity) = tool.identity() else {
        return Ok(Err(VersionRejection::NoAuthor));
    };
    if op.author != identity.author {
        return Ok(Err(VersionRejection::NotTheAuthor));
    }
    if op.op_type != VERSION_OP_TYPE {
        return Ok(Err(VersionRejection::NotAVersion));
    }
    let Ok(version) = serde_json::from_value::<Version>(op.payload.clone()) else {
        return Ok(Err(VersionRejection::Malformed));
    };
    if !is_hash(&version.bundle) || !is_hash(&version.rules) {
        return Ok(Err(VersionRejection::Malformed));
    }
    if seq == 0 && version.bundle != identity.original_bundle_hash {
        return Ok(Err(VersionRejection::NotTheOriginal));
    }
    let before: Vec<String> = database
        .log_from(&tool.versions_topic_id(), &identity.author, 0)?
        .into_iter()
        .take_while(|(earlier, _)| *earlier < seq)
        .filter_map(|(_, op)| op.payload["rules"].as_str().map(str::to_string))
        .collect();
    let replaced = &before[..before.len().saturating_sub(1)];
    if before.last() != Some(&version.rules) && replaced.contains(&version.rules) {
        return Ok(Err(VersionRejection::RulesCameBack));
    }
    Ok(Ok(()))
}

/// Every version the author published that this device has, oldest first. One
/// author's log has one order, so there is always one newest version.
pub fn read(database: &Database, tool: &Tool) -> Result<Vec<Version>, DatabaseError> {
    let Some(identity) = tool.identity() else {
        return Ok(Vec::new());
    };
    let mut versions: Vec<Version> = Vec::new();
    for (_, op) in database.log_from(&tool.versions_topic_id(), &identity.author, 0)? {
        let Ok(mut version) = serde_json::from_value::<Version>(op.payload) else {
            continue;
        };
        version.hash = op.hash;
        versions.push(version);
    }
    Ok(versions)
}

/// Each set of rules the tool has had, oldest first. Rules never come back
/// once replaced, so each has one place here.
pub fn rules_in_order(database: &Database, tool: &Tool) -> Result<Vec<String>, DatabaseError> {
    let mut rules: Vec<String> = Vec::new();
    for version in read(database, tool)? {
        if rules.last() != Some(&version.rules) {
            rules.push(version.rules);
        }
    }
    Ok(rules)
}

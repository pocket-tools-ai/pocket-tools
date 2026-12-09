//! A tool's versions: what its author publishes in the topic every tool has
//! for them. Each pins a bundle by its hash and states the hash of that
//! bundle's rules files. Every other operation names the version it was
//! written under, and is judged by that version's rules.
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
    /// The hash of the operation that published it: what other operations
    /// carry as their `rules_hash`.
    #[serde(skip)]
    pub hash: String,
    /// The hash of the bundle's zip.
    pub bundle: String,
    /// The hash of the bundle's rules files.
    pub rules: String,
    /// How many times the rules had changed by this version: operations
    /// can't build on ones written after more rule changes than their own.
    #[serde(skip)]
    pub era: u64,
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
/// another tool in the network of this one.
pub fn check(tool: &Tool, seq: u64, op: &Op) -> Result<(), VersionRejection> {
    let identity = tool.identity().ok_or(VersionRejection::NoAuthor)?;
    if op.author != identity.author {
        return Err(VersionRejection::NotTheAuthor);
    }
    if op.op_type != VERSION_OP_TYPE {
        return Err(VersionRejection::NotAVersion);
    }
    let version: Version =
        serde_json::from_value(op.payload.clone()).map_err(|_| VersionRejection::Malformed)?;
    if !is_hash(&version.bundle) || !is_hash(&version.rules) {
        return Err(VersionRejection::Malformed);
    }
    if seq == 0 && version.bundle != identity.original_bundle_hash {
        return Err(VersionRejection::NotTheOriginal);
    }
    Ok(())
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
        version.era = match versions.last() {
            None => 0,
            Some(previous) if previous.rules == version.rules => previous.era,
            Some(previous) => previous.era + 1,
        };
        versions.push(version);
    }
    Ok(versions)
}

//! A tool's versions: what its author publishes in the topic every tool has
//! for them. Each pins a bundle by its hash and states the hash of that
//! bundle's rules files. Every other operation names the rules it was
//! written under, and is judged by them once a version has them.
//!
//! The rules of this topic are the app's own, the same for every tool and
//! every version of it: only the author publishes versions.

use serde::{Deserialize, Serialize};
use tool::{BundleHash, RulesHash, Tool};

use crate::{Database, DatabaseError, Op};

/// What the tool's author publishes in the versions topic.
pub const VERSION_OP_TYPE: &str = "version";

/// A version of the tool, as its author published it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    /// The hash of the operation that published it.
    #[serde(skip)]
    pub hash: String,
    pub bundle: BundleHash,
    pub rules: RulesHash,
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
    #[error("a tool's first version has the rules its genesis names, and these are others")]
    NotTheGenesisRules,
    #[error(
        "these rules were the tool's before and were replaced: they can't come back as they were"
    )]
    RulesCameBack,
}

/// The app's rules for the versions topic. The tool's genesis names its
/// author, who alone publishes versions, and the rules it began with, which
/// the first version must have: so a tool's network can only begin one way.
/// And rules never come back once replaced: each set has one place in the
/// tool's past, which is how the rules an operation names say when it was
/// written. Called once every earlier operation in the author's log is
/// valid, so the versions this device has are the ones before `op`.
pub fn check(
    database: &Database,
    tool: &Tool,
    op: &Op,
) -> Result<Result<(), VersionRejection>, DatabaseError> {
    let Some(genesis) = tool.genesis() else {
        return Ok(Err(VersionRejection::NoAuthor));
    };
    if op.op_type != VERSION_OP_TYPE {
        return Ok(Err(VersionRejection::NotAVersion));
    }
    if op.author != genesis.author {
        return Ok(Err(VersionRejection::NotTheAuthor));
    }
    let Ok(version) = serde_json::from_value::<Version>(op.payload.clone()) else {
        return Ok(Err(VersionRejection::Malformed));
    };
    let in_order = rules_in_order(database, tool)?;
    if in_order.is_empty() && version.rules != genesis.rules {
        return Ok(Err(VersionRejection::NotTheGenesisRules));
    }
    if in_order.last() != Some(&version.rules) && in_order.contains(&version.rules) {
        return Ok(Err(VersionRejection::RulesCameBack));
    }
    Ok(Ok(()))
}

/// Every version the author published that this device has, oldest first. One
/// author's log has one order, so there is always one newest version.
pub fn read(database: &Database, tool: &Tool) -> Result<Vec<Version>, DatabaseError> {
    let Some(genesis) = tool.genesis() else {
        return Ok(Vec::new());
    };
    let mut versions: Vec<Version> = Vec::new();
    for (_, op) in database.log_from(&tool.versions_topic_id(), &genesis.author, 0)? {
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
pub fn rules_in_order(database: &Database, tool: &Tool) -> Result<Vec<RulesHash>, DatabaseError> {
    let mut rules: Vec<RulesHash> = Vec::new();
    for version in read(database, tool)? {
        if rules.last() != Some(&version.rules) {
            rules.push(version.rules);
        }
    }
    Ok(rules)
}

//! A tool's versions: what its author publishes in the topic every tool has
//! for them. Each pins a bundle by its hash and states the hash of that
//! bundle's rules files. Every other operation names the rules it was
//! written under, and is judged by them once a version has them.
//!
//! Anyone else who has the tool can ask for a change there: a change request
//! names the whole edited bundle, the version it was made on and, in a
//! sentence, what changed. It stays open until a version accepts it.
//!
//! The rules of this topic are the app's own, the same for every tool and
//! every version of it: only the author publishes versions, and only others
//! ask for changes.

use serde::{Deserialize, Serialize};
use tool::{Tool, VERSIONS_TOPIC_TYPE, is_hash};

use crate::{Database, DatabaseError, Op, Topic};

/// What the tool's author publishes in the versions topic.
pub const VERSION_OP_TYPE: &str = "version";
/// What anyone else publishes there.
pub const CHANGE_REQUEST_OP_TYPE: &str = "change-request";
/// How long a change request's summary may be, in characters: it is a
/// stranger's text on the author's screen.
pub const MAX_SUMMARY_CHARS: usize = 500;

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
    /// The change request this version takes in, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepts: Option<String>,
}

/// A change someone asks the tool's author for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangeRequest {
    /// The hash of the operation that asks for it.
    #[serde(skip)]
    pub hash: String,
    /// Who asks.
    #[serde(skip)]
    pub author: String,
    #[serde(skip)]
    pub timestamp: u64,
    /// The hash of the whole edited bundle's zip.
    pub bundle: String,
    /// The hash of that bundle's rules files, as whoever asks says: the
    /// author checks it against the bundle before accepting.
    pub rules: String,
    /// The version it was made on: the hash of its operation.
    pub based_on: String,
    /// What changed, in a sentence.
    pub summary: String,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum VersionRejection {
    #[error("this tool is nobody's yet, so nobody can publish versions of it")]
    NoAuthor,
    #[error("only the tool's author publishes its versions")]
    NotTheAuthor,
    #[error("the versions topic only takes versions and change requests")]
    NotAVersion,
    #[error("the tool's author publishes versions, and does not ask for changes")]
    AuthorAsks,
    #[error("it is not made on a version of the tool that it builds on")]
    NotBasedOnAVersion,
    #[error("its summary is longer than {MAX_SUMMARY_CHARS} characters")]
    SummaryTooLong,
    #[error("it accepts something that is not a change request it builds on")]
    AcceptsNothing,
    #[error("it does not name a bundle and its rules by their hashes")]
    Malformed,
    #[error("a tool's first version has the rules its origin names, and these are others")]
    NotTheOriginalRules,
    #[error(
        "these rules were the tool's before and were replaced: they can't come back as they were"
    )]
    RulesCameBack,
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
/// author's log. The tool's origin names its author, who alone publishes
/// versions, and the rules it began with, which the first version must
/// have: so a tool's network can only begin one way. And rules never come
/// back once replaced: each set has one place in the tool's past, which is
/// how the rules an operation names say when it was written.
pub fn check(
    database: &Database,
    tool: &Tool,
    seq: u64,
    op: &Op,
) -> Result<Result<(), VersionRejection>, DatabaseError> {
    let Some(origin) = tool.origin() else {
        return Ok(Err(VersionRejection::NoAuthor));
    };
    if op.op_type == CHANGE_REQUEST_OP_TYPE {
        return check_change_request(database, tool, &origin.author, op);
    }
    if op.op_type != VERSION_OP_TYPE {
        return Ok(Err(VersionRejection::NotAVersion));
    }
    if op.author != origin.author {
        return Ok(Err(VersionRejection::NotTheAuthor));
    }
    let Ok(version) = serde_json::from_value::<Version>(op.payload.clone()) else {
        return Ok(Err(VersionRejection::Malformed));
    };
    if !is_hash(&version.bundle) || !is_hash(&version.rules) {
        return Ok(Err(VersionRejection::Malformed));
    }
    if seq == 0 && version.rules != origin.rules {
        return Ok(Err(VersionRejection::NotTheOriginalRules));
    }
    let before: Vec<String> = database
        .log_from(&tool.versions_topic_id(), &origin.author, 0)?
        .into_iter()
        .take_while(|(earlier, _)| *earlier < seq)
        .filter_map(|(_, op)| op.payload["rules"].as_str().map(str::to_string))
        .collect();
    let replaced = &before[..before.len().saturating_sub(1)];
    if before.last() != Some(&version.rules) && replaced.contains(&version.rules) {
        return Ok(Err(VersionRejection::RulesCameBack));
    }
    if let Some(accepted) = &version.accepts {
        let is_a_request = op.deps.contains(accepted)
            && in_versions_topic(database, tool, accepted)?
                .is_some_and(|accepted| accepted.op_type == CHANGE_REQUEST_OP_TYPE);
        if !is_a_request {
            return Ok(Err(VersionRejection::AcceptsNothing));
        }
    }
    Ok(Ok(()))
}

/// The valid operation with this hash, if it is in the tool's versions
/// topic.
fn in_versions_topic(
    database: &Database,
    tool: &Tool,
    hash: &str,
) -> Result<Option<Op>, DatabaseError> {
    Ok(database
        .valid_op(hash)?
        .filter(|stored| stored.topic == tool.versions_topic_id())
        .map(|stored| stored.op))
}

/// Anyone but the author may ask for a change, made on a version the
/// request builds on, so it has arrived wherever the request is read.
fn check_change_request(
    database: &Database,
    tool: &Tool,
    tool_author: &str,
    op: &Op,
) -> Result<Result<(), VersionRejection>, DatabaseError> {
    if op.author == tool_author {
        return Ok(Err(VersionRejection::AuthorAsks));
    }
    let Ok(request) = serde_json::from_value::<ChangeRequest>(op.payload.clone()) else {
        return Ok(Err(VersionRejection::Malformed));
    };
    if !is_hash(&request.bundle) || !is_hash(&request.rules) {
        return Ok(Err(VersionRejection::Malformed));
    }
    if request.summary.chars().count() > MAX_SUMMARY_CHARS {
        return Ok(Err(VersionRejection::SummaryTooLong));
    }
    let on_a_version = op.deps.contains(&request.based_on)
        && in_versions_topic(database, tool, &request.based_on)?.is_some_and(|version| {
            version.op_type == VERSION_OP_TYPE && version.author == tool_author
        });
    if !on_a_version {
        return Ok(Err(VersionRejection::NotBasedOnAVersion));
    }
    Ok(Ok(()))
}

/// The change requests no version has accepted, oldest first.
pub fn change_requests(
    database: &Database,
    tool: &Tool,
) -> Result<Vec<ChangeRequest>, DatabaseError> {
    let accepted: Vec<String> = read(database, tool)?
        .into_iter()
        .filter_map(|version| version.accepts)
        .collect();
    let topic = tool.versions_topic_id();
    let mut requests = Vec::new();
    for author in database.authors(&topic)? {
        for (_, op) in database.log_from(&topic, &author, 0)? {
            if op.op_type != CHANGE_REQUEST_OP_TYPE || accepted.contains(&op.hash) {
                continue;
            }
            let Ok(mut request) = serde_json::from_value::<ChangeRequest>(op.payload) else {
                continue;
            };
            request.hash = op.hash;
            request.author = op.author;
            request.timestamp = op.timestamp;
            requests.push(request);
        }
    }
    requests.sort_by(|a, b| (a.timestamp, &a.hash).cmp(&(b.timestamp, &b.hash)));
    Ok(requests)
}

/// Every version the author published that this device has, oldest first. One
/// author's log has one order, so there is always one newest version.
pub fn read(database: &Database, tool: &Tool) -> Result<Vec<Version>, DatabaseError> {
    let Some(origin) = tool.origin() else {
        return Ok(Vec::new());
    };
    let mut versions: Vec<Version> = Vec::new();
    for (_, op) in database.log_from(&tool.versions_topic_id(), &origin.author, 0)? {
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

//! A tool's versions: what its author publishes in the topic every tool has
//! for them. Each pins a bundle by its hash and states the hash of that
//! bundle's rules files. Every other operation names the rules it was
//! written under, and is judged by them once a version has them.
//!
//! Anyone else who has the tool can ask for a change there: a change request
//! names the whole edited bundle and the version it was made on. It says
//! nothing of what changed in words: those would be a stranger's, so the
//! author's own side says what changed. It stays open until the author
//! answers it: a version that accepts it, or a decline.
//!
//! The rules of this topic are the app's own, the same for every tool and
//! every version of it: only the author publishes versions and answers
//! requests, and only others ask for changes.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tool::{BlobHash, BundleHash, Genesis, RulesHash, Tool};

use crate::{Database, DatabaseError, Op};

/// What the tool's author publishes in the versions topic.
pub const VERSION_OP_TYPE: &str = "version";
/// What anyone else publishes there.
pub const CHANGE_REQUEST_OP_TYPE: &str = "change-request";
/// What the author publishes there to turn a change request down.
pub const DECLINE_OP_TYPE: &str = "decline";

/// A version of the tool, as its author published it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    /// The hash of the operation that published it.
    #[serde(skip)]
    pub hash: String,
    pub bundle: BundleHash,
    pub rules: RulesHash,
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
    /// The whole edited bundle.
    pub bundle: BundleHash,
    /// As whoever asks says: the author checks it against the bundle before
    /// accepting.
    pub rules: RulesHash,
    /// The version it was made on: the hash of its operation.
    pub based_on: String,
    /// As this device has seen the author's answers.
    #[serde(skip)]
    pub state: RequestState,
}

/// Where a change request stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RequestState {
    #[default]
    Waiting,
    Accepted,
    Declined,
}

/// What the author publishes to turn a change request down.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decline {
    pub declines: String,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum VersionRejection {
    #[error("only the tool's author publishes its versions and answers change requests")]
    NotTheAuthor,
    #[error("the versions topic only takes versions, change requests and declines")]
    NotAVersion,
    #[error("the tool's author publishes versions, and does not ask for changes")]
    AuthorAsks,
    #[error("it is not made on a version of the tool that it builds on")]
    NotBasedOnAVersion,
    #[error("it answers something that is not a waiting change request it builds on")]
    AnswersNothing,
    #[error(
        "it does not name its bundle and its rules by their hashes, and the bundle alone as its blob"
    )]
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
/// valid, so the versions this device has are the ones before `op`. Anyone
/// else may only ask for changes.
pub fn check(
    database: &Database,
    tool: &Tool,
    genesis: &Genesis,
    op: &Op,
) -> Result<Result<(), VersionRejection>, DatabaseError> {
    if op.op_type == CHANGE_REQUEST_OP_TYPE {
        return check_change_request(database, tool, &genesis.author, op);
    }
    if op.op_type != VERSION_OP_TYPE && op.op_type != DECLINE_OP_TYPE {
        return Ok(Err(VersionRejection::NotAVersion));
    }
    if op.author != genesis.author {
        return Ok(Err(VersionRejection::NotTheAuthor));
    }
    if op.op_type == DECLINE_OP_TYPE {
        let Ok(decline) = serde_json::from_value::<Decline>(op.payload.clone()) else {
            return Ok(Err(VersionRejection::Malformed));
        };
        if !op.blobs.is_empty() {
            return Ok(Err(VersionRejection::Malformed));
        }
        if !answers_a_waiting_request(database, tool, genesis, op, &decline.declines)? {
            return Ok(Err(VersionRejection::AnswersNothing));
        }
        return Ok(Ok(()));
    }
    let Ok(version) = serde_json::from_value::<Version>(op.payload.clone()) else {
        return Ok(Err(VersionRejection::Malformed));
    };
    if !names_only(op, version.bundle) {
        return Ok(Err(VersionRejection::Malformed));
    }
    let in_order = rules_in_order(database, tool, genesis)?;
    if in_order.is_empty() && version.rules != genesis.rules {
        return Ok(Err(VersionRejection::NotTheGenesisRules));
    }
    if in_order.last() != Some(&version.rules) && in_order.contains(&version.rules) {
        return Ok(Err(VersionRejection::RulesCameBack));
    }
    if let Some(accepted) = &version.accepts
        && !answers_a_waiting_request(database, tool, genesis, op, accepted)?
    {
        return Ok(Err(VersionRejection::AnswersNothing));
    }
    Ok(Ok(()))
}

/// Whether `op` builds on the change request `answered`, which no earlier
/// operation of the author's has answered.
fn answers_a_waiting_request(
    database: &Database,
    tool: &Tool,
    genesis: &Genesis,
    op: &Op,
    answered: &str,
) -> Result<bool, DatabaseError> {
    let is_a_request = op.deps.iter().any(|dep| dep == answered)
        && in_versions_topic(database, tool, answered)?
            .is_some_and(|request| request.op_type == CHANGE_REQUEST_OP_TYPE);
    Ok(is_a_request && !answers(database, tool, genesis)?.contains_key(answered))
}

/// The author's answer to each change request they answered.
fn answers(
    database: &Database,
    tool: &Tool,
    genesis: &Genesis,
) -> Result<HashMap<String, RequestState>, DatabaseError> {
    let mut answers = HashMap::new();
    for (_, op) in database.log_from(&tool.versions_topic_id(), &genesis.author, 0)? {
        let answered = match op.op_type.as_str() {
            VERSION_OP_TYPE => serde_json::from_value::<Version>(op.payload)
                .ok()
                .and_then(|version| version.accepts)
                .map(|request| (request, RequestState::Accepted)),
            DECLINE_OP_TYPE => serde_json::from_value::<Decline>(op.payload)
                .ok()
                .map(|decline| (decline.declines, RequestState::Declined)),
            _ => None,
        };
        answers.extend(answered);
    }
    Ok(answers)
}

/// A version or a change request names one blob: its bundle, which travels
/// with it.
fn names_only(op: &Op, bundle: BundleHash) -> bool {
    op.blobs == [BlobHash::from(*bundle.as_bytes())]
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
    if !names_only(op, request.bundle) {
        return Ok(Err(VersionRejection::Malformed));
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

/// Every change request, answered or not, oldest first.
pub fn change_requests(
    database: &Database,
    tool: &Tool,
    genesis: &Genesis,
) -> Result<Vec<ChangeRequest>, DatabaseError> {
    let answers = answers(database, tool, genesis)?;
    let topic = tool.versions_topic_id();
    let mut requests = Vec::new();
    for author in database.authors(&topic)? {
        for (_, op) in database.log_from(&topic, &author, 0)? {
            if op.op_type != CHANGE_REQUEST_OP_TYPE {
                continue;
            }
            let Ok(mut request) = serde_json::from_value::<ChangeRequest>(op.payload) else {
                continue;
            };
            request.state = answers.get(&op.hash).copied().unwrap_or_default();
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
pub fn read(
    database: &Database,
    tool: &Tool,
    genesis: &Genesis,
) -> Result<Vec<Version>, DatabaseError> {
    let mut versions: Vec<Version> = Vec::new();
    for (_, op) in database.log_from(&tool.versions_topic_id(), &genesis.author, 0)? {
        if op.op_type != VERSION_OP_TYPE {
            continue;
        }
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
pub fn rules_in_order(
    database: &Database,
    tool: &Tool,
    genesis: &Genesis,
) -> Result<Vec<RulesHash>, DatabaseError> {
    let mut rules: Vec<RulesHash> = Vec::new();
    for version in read(database, tool, genesis)? {
        if rules.last() != Some(&version.rules) {
            rules.push(version.rules);
        }
    }
    Ok(rules)
}

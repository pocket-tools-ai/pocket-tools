//! A tool's versions: what its author publishes in the topic every tool has
//! for them. Each pins a bundle by its hash and states the hash of that
//! bundle's rules files. Every other operation names the rules it was
//! written under, and is validated by them once a version has them.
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

mod publishing;
mod updates;

pub use updates::{Update, published_by_its_author};

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::broadcast;
use tool::{BlobHash, BundleHash, Genesis, RulesHash, Tool};

use crate::{Database, DatabaseError, NodeError, Op, Rejection, StoredOp, ToolStore};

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decline {
    declines: String,
}

/// What is published in the versions topic. It travels as an envelope like
/// any operation's, with its type and payload; here it is one of these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionOp {
    /// The tool's author publishes a version, taking in the change request
    /// `accepts` if it does.
    Version {
        bundle: BundleHash,
        rules: RulesHash,
        accepts: Option<String>,
    },
    /// Anyone else asks for a change, made on the version `based_on`.
    ChangeRequest {
        bundle: BundleHash,
        rules: RulesHash,
        based_on: String,
    },
    /// The author turns a change request down.
    Decline { declines: String },
}

impl VersionOp {
    pub fn op_type(&self) -> &'static str {
        match self {
            VersionOp::Version { .. } => VERSION_OP_TYPE,
            VersionOp::ChangeRequest { .. } => CHANGE_REQUEST_OP_TYPE,
            VersionOp::Decline { .. } => DECLINE_OP_TYPE,
        }
    }

    pub fn payload(&self) -> Value {
        match self {
            VersionOp::Version {
                bundle,
                rules,
                accepts: Some(accepts),
            } => json!({ "bundle": bundle, "rules": rules, "accepts": accepts }),
            VersionOp::Version { bundle, rules, .. } => json!({ "bundle": bundle, "rules": rules }),
            VersionOp::ChangeRequest {
                bundle,
                rules,
                based_on,
            } => json!({ "bundle": bundle, "rules": rules, "basedOn": based_on }),
            VersionOp::Decline { declines } => json!({ "declines": declines }),
        }
    }

    /// A version or a change request names one blob: its bundle, which
    /// travels with it.
    pub fn blobs(&self) -> Vec<BlobHash> {
        match self {
            VersionOp::Version { bundle, .. } | VersionOp::ChangeRequest { bundle, .. } => {
                vec![BlobHash::from(*bundle.as_bytes())]
            }
            VersionOp::Decline { .. } => Vec::new(),
        }
    }

    /// The operation it answers or was made on, which it must build on.
    fn refers_to(&self) -> Option<&str> {
        match self {
            VersionOp::Version { accepts, .. } => accepts.as_deref(),
            VersionOp::ChangeRequest { based_on, .. } => Some(based_on),
            VersionOp::Decline { declines } => Some(declines),
        }
    }

    /// What a stored operation of the versions topic says, if it is one of
    /// these and names what it should as its blobs.
    fn of(op: &Op) -> Option<VersionOp> {
        let version_op = match op.op_type.as_str() {
            VERSION_OP_TYPE => {
                let version = serde_json::from_value::<Version>(op.payload.clone()).ok()?;
                VersionOp::Version {
                    bundle: version.bundle,
                    rules: version.rules,
                    accepts: version.accepts,
                }
            }
            CHANGE_REQUEST_OP_TYPE => {
                let request = serde_json::from_value::<ChangeRequest>(op.payload.clone()).ok()?;
                VersionOp::ChangeRequest {
                    bundle: request.bundle,
                    rules: request.rules,
                    based_on: request.based_on,
                }
            }
            DECLINE_OP_TYPE => {
                let decline = serde_json::from_value::<Decline>(op.payload.clone()).ok()?;
                VersionOp::Decline {
                    declines: decline.declines,
                }
            }
            _ => return None,
        };
        (version_op.blobs() == op.blobs).then_some(version_op)
    }
}

/// What changes in the versions topic, as this device hears of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionsEvent {
    VersionPublished(Version),
    ChangeRequested(ChangeRequest),
    ChangeRequestDeclined { request: String },
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum VersionRejection {
    #[error("only the tool's author publishes its versions and answers change requests")]
    NotTheAuthor,
    #[error("the tool's author publishes versions, and does not ask for changes")]
    AuthorAsks,
    #[error("it is not made on a version of the tool that it builds on")]
    NotBasedOnAVersion,
    #[error("it answers something that is not a waiting change request it builds on")]
    AnswersNothing,
    #[error(
        "it is not a version, a change request or a decline that names its bundle and its rules by their hashes, and the bundle alone as its blob"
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
pub(crate) fn validate(
    database: &Database,
    tool: &Tool,
    genesis: &Genesis,
    op: &Op,
) -> Result<Result<(), VersionRejection>, DatabaseError> {
    let Some(version_op) = VersionOp::of(op) else {
        return Ok(Err(VersionRejection::Malformed));
    };
    let by_the_author = op.author == genesis.author;
    match version_op {
        VersionOp::ChangeRequest { based_on, .. } => {
            if by_the_author {
                return Ok(Err(VersionRejection::AuthorAsks));
            }
            // Made on a version the request builds on, so it has arrived
            // wherever the request is read.
            let on_a_version = op.deps.contains(&based_on)
                && in_versions_topic(database, tool, &based_on)?.is_some_and(|version| {
                    version.op_type == VERSION_OP_TYPE && version.author == genesis.author
                });
            if !on_a_version {
                return Ok(Err(VersionRejection::NotBasedOnAVersion));
            }
        }
        VersionOp::Decline { declines } => {
            if !by_the_author {
                return Ok(Err(VersionRejection::NotTheAuthor));
            }
            if !answers_a_waiting_request(database, tool, genesis, op, &declines)? {
                return Ok(Err(VersionRejection::AnswersNothing));
            }
        }
        VersionOp::Version { rules, accepts, .. } => {
            if !by_the_author {
                return Ok(Err(VersionRejection::NotTheAuthor));
            }
            let in_order = rules_in_order(database, tool, genesis)?;
            if in_order.is_empty() && rules != genesis.rules {
                return Ok(Err(VersionRejection::NotTheGenesisRules));
            }
            if in_order.last() != Some(&rules) && in_order.contains(&rules) {
                return Ok(Err(VersionRejection::RulesCameBack));
            }
            if let Some(accepted) = &accepts
                && !answers_a_waiting_request(database, tool, genesis, op, accepted)?
            {
                return Ok(Err(VersionRejection::AnswersNothing));
            }
        }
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
        let answered = match VersionOp::of(&op) {
            Some(VersionOp::Version {
                accepts: Some(request),
                ..
            }) => Some((request, RequestState::Accepted)),
            Some(VersionOp::Decline { declines }) => Some((declines, RequestState::Declined)),
            _ => None,
        };
        answers.extend(answered);
    }
    Ok(answers)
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

fn change_request(op: Op) -> Option<ChangeRequest> {
    let mut request = serde_json::from_value::<ChangeRequest>(op.payload).ok()?;
    request.hash = op.hash;
    request.author = op.author;
    request.timestamp = op.timestamp;
    Some(request)
}

fn version(op: Op) -> Option<Version> {
    let mut version = serde_json::from_value::<Version>(op.payload).ok()?;
    version.hash = op.hash;
    Some(version)
}

/// Every change request, answered or not, oldest first.
fn change_requests(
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
            let Some(mut request) = change_request(op) else {
                continue;
            };
            request.state = answers.get(&request.hash).copied().unwrap_or_default();
            requests.push(request);
        }
    }
    requests.sort_by(|a, b| (a.timestamp, &a.hash).cmp(&(b.timestamp, &b.hash)));
    Ok(requests)
}

/// Every version the author published that this device has, oldest first. One
/// author's log has one order, so there is always one newest version.
fn read(database: &Database, tool: &Tool, genesis: &Genesis) -> Result<Vec<Version>, DatabaseError> {
    let mut versions: Vec<Version> = Vec::new();
    for (_, op) in database.log_from(&tool.versions_topic_id(), &genesis.author, 0)? {
        if op.op_type == VERSION_OP_TYPE {
            versions.extend(version(op));
        }
    }
    Ok(versions)
}

/// Each set of rules the tool has had, oldest first. Rules never come back
/// once replaced, so each has one place here.
pub(crate) fn rules_in_order(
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

/// Past these, whoever listens too slowly misses some: it then reads the
/// versions and the change requests again.
const VERSIONS_EVENTS_KEPT: usize = 64;

pub(crate) fn events_channel() -> broadcast::Sender<VersionsEvent> {
    broadcast::channel(VERSIONS_EVENTS_KEPT).0
}

/// What an operation of the versions topic that just became valid tells
/// whoever listens.
pub(crate) fn event(became_valid: StoredOp) -> Option<VersionsEvent> {
    match VersionOp::of(&became_valid.op)? {
        VersionOp::Version { .. } => version(became_valid.op).map(VersionsEvent::VersionPublished),
        VersionOp::ChangeRequest { .. } => {
            change_request(became_valid.op).map(VersionsEvent::ChangeRequested)
        }
        VersionOp::Decline { declines } => {
            Some(VersionsEvent::ChangeRequestDeclined { request: declines })
        }
    }
}

impl ToolStore {
    /// Every version the author published that this device has, oldest first.
    pub fn versions(&self) -> Result<Vec<Version>, NodeError> {
        Ok(read(&self.database(), &self.tool, self.genesis())?)
    }

    /// Every change request, each as the author answered it, oldest first.
    pub fn change_requests(&self) -> Result<Vec<ChangeRequest>, NodeError> {
        Ok(change_requests(
            &self.database(),
            &self.tool,
            self.genesis(),
        )?)
    }

    /// Each version, change request and decline that becomes valid from now
    /// on. What is there already is read with `versions` and
    /// `change_requests`.
    pub fn versions_events(&self) -> broadcast::Receiver<VersionsEvent> {
        self.versions_events.subscribe()
    }

    /// Whether this device can write: the author has published a version
    /// with the rules of the bundle it runs, which is what it writes under.
    /// Not until the author's versions arrive, and never if the author
    /// didn't publish these rules.
    pub fn can_write(&self) -> Result<bool, NodeError> {
        self.can_write_in(&self.database())
    }

    pub(crate) fn can_write_in(&self, database: &Database) -> Result<bool, NodeError> {
        let versions = read(database, &self.tool, self.genesis())?;
        Ok(versions
            .iter()
            .any(|version| version.rules == self.tool.rules_hash()))
    }

    /// Validates what `author` is about to publish in the versions topic,
    /// before it is signed, and returns what it builds on: everything in
    /// the topic so far, what it answers or was made on among it.
    pub fn prepare_version_op(
        &self,
        author: &str,
        version_op: &VersionOp,
    ) -> Result<Vec<String>, NodeError> {
        let database = self.database();
        let mut deps = database.heads(&self.tool.versions_topic_id())?;
        if let Some(referred) = version_op.refers_to()
            && !deps.iter().any(|dep| dep == referred)
        {
            deps.push(referred.to_string());
        }
        let draft = Op {
            hash: String::new(),
            author: author.to_string(),
            timestamp: 0,
            op_type: version_op.op_type().to_string(),
            payload: version_op.payload(),
            deps: deps.clone(),
            blobs: version_op.blobs(),
            rules: String::new(),
        };
        validate(&database, &self.tool, self.genesis(), &draft)?.map_err(Rejection::from)?;
        Ok(deps)
    }
}

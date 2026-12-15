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

pub mod store;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tool::{BlobHash, BundleHash, Op, RulesHash};

pub use store::{VersionsStore, WantedBundle};

/// What the tool's author publishes in the versions topic.
pub const VERSION_OP_TYPE: &str = "version";
/// What anyone else publishes there.
pub const CHANGE_REQUEST_OP_TYPE: &str = "change-request";
/// What the author publishes there to turn a change request down.
pub const DECLINE_OP_TYPE: &str = "decline";

/// A version of the tool, as its author published it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    /// The hash of the operation that published it.
    pub hash: String,
    pub bundle: BundleHash,
    pub rules: RulesHash,
    /// The change request this version takes in, if it does.
    pub accepts: Option<String>,
}

/// A change someone asks the tool's author for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeRequest {
    /// The hash of the operation that asks for it.
    pub hash: String,
    /// Who asks.
    pub author: String,
    pub timestamp: u64,
    /// The whole edited bundle.
    pub bundle: BundleHash,
    /// As whoever asks says: the author checks it against the bundle before
    /// accepting.
    pub rules: RulesHash,
    /// The version it was made on: the hash of its operation.
    pub based_on: String,
    /// As this device has seen the author's answers.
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

/// What is published in the versions topic. It travels as the type and
/// payload of an operation like any other; here it is one of these.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionPayload {
    bundle: BundleHash,
    rules: RulesHash,
    #[serde(default)]
    accepts: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChangeRequestPayload {
    bundle: BundleHash,
    rules: RulesHash,
    based_on: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclinePayload {
    declines: String,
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

    /// The bundle a version or a change request names, which travels with
    /// it as its one blob.
    pub fn bundle(&self) -> Option<BundleHash> {
        match self {
            VersionOp::Version { bundle, .. } | VersionOp::ChangeRequest { bundle, .. } => {
                Some(*bundle)
            }
            VersionOp::Decline { .. } => None,
        }
    }

    pub fn blobs(&self) -> Vec<BlobHash> {
        self.bundle()
            .map(|bundle| BlobHash::from(*bundle.as_bytes()))
            .into_iter()
            .collect()
    }

    /// The operation it answers or was made on, which it builds on: it is
    /// validated once that one is.
    pub fn refers_to(&self) -> Option<&str> {
        match self {
            VersionOp::Version { accepts, .. } => accepts.as_deref(),
            VersionOp::ChangeRequest { based_on, .. } => Some(based_on),
            VersionOp::Decline { declines } => Some(declines),
        }
    }

    /// What an operation of the versions topic says, if it is one of these
    /// and names its bundle alone as its blob.
    pub(crate) fn of(op: &Op) -> Option<VersionOp> {
        let payload = op.payload.clone();
        let version_op = match op.op_type.as_str() {
            VERSION_OP_TYPE => {
                let version = serde_json::from_value::<VersionPayload>(payload).ok()?;
                VersionOp::Version {
                    bundle: version.bundle,
                    rules: version.rules,
                    accepts: version.accepts,
                }
            }
            CHANGE_REQUEST_OP_TYPE => {
                let request = serde_json::from_value::<ChangeRequestPayload>(payload).ok()?;
                VersionOp::ChangeRequest {
                    bundle: request.bundle,
                    rules: request.rules,
                    based_on: request.based_on,
                }
            }
            DECLINE_OP_TYPE => {
                let decline = serde_json::from_value::<DeclinePayload>(payload).ok()?;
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

/// Why the app's rules refuse what someone is about to publish in the
/// versions topic.
#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum VersionRejection {
    #[error("only the tool's author publishes its versions and answers change requests")]
    NotTheAuthor,
    #[error("the tool's author publishes versions, and does not ask for changes")]
    AuthorAsks,
    #[error("it is not made on a version of the tool that this device has")]
    NotBasedOnAVersion,
    #[error("it answers something that is not a waiting change request")]
    AnswersNothing,
    #[error("a tool's first version has the rules its genesis names, and these are others")]
    NotTheGenesisRules,
    #[error(
        "these rules were the tool's before and were replaced: they can't come back as they were"
    )]
    RulesCameBack,
}

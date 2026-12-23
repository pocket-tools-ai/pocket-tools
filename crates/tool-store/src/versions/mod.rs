//! A tool's versions: what its author publishes in the topic every tool has
//! for them. Each pins a bundle by its hash and states the hash of that
//! bundle's rules. It says what the tool is
//! called too, which none of its files does. Every other operation names
//! the rules it was written under, and is validated by them once a version
//! has them.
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
use tool::{Author, BlobHash, BundleHash, OpHash, RulesHash};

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
    /// The operation that published it.
    pub hash: OpHash,
    /// What the tool is called from this version on.
    pub name: String,
    pub bundle: BundleHash,
    pub rules: RulesHash,
    /// The change request this version takes in, if it does.
    pub accepts: Option<OpHash>,
}

/// A change someone asks the tool's author for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeRequest {
    /// The operation that asks for it.
    pub hash: OpHash,
    /// Who asks.
    pub author: Author,
    pub timestamp: u64,
    /// What they would have the tool called: as it is, unless they ask for
    /// another name.
    pub name: String,
    /// The whole edited bundle.
    pub bundle: BundleHash,
    /// As whoever asks says: the author checks it against the bundle before
    /// accepting.
    pub rules: RulesHash,
    /// The version it was made on: the operation that published it.
    pub based_on: OpHash,
    /// As this device has seen the author's answers.
    pub state: RequestState,
}

/// Where a change request stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum RequestState {
    #[default]
    Waiting,
    Accepted,
    Declined,
}

/// What is published in the versions topic: the whole of what an operation
/// there says, which is how it travels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionOp {
    /// The tool's author publishes a version, taking in the change request
    /// `accepts` if it does.
    Version {
        name: String,
        bundle: BundleHash,
        rules: RulesHash,
        accepts: Option<OpHash>,
    },
    /// Anyone else asks for a change, made on the version `based_on`.
    ChangeRequest {
        name: String,
        bundle: BundleHash,
        rules: RulesHash,
        based_on: OpHash,
    },
    /// The author turns a change request down.
    Decline { declines: OpHash },
}

/// An operation of the versions topic as it arrives, signed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedVersionOp {
    pub hash: OpHash,
    pub author: Author,
    /// Its position in its author's log, from 0.
    pub seq: u64,
    pub timestamp: u64,
    pub op: VersionOp,
}

impl VersionOp {
    pub fn op_type(&self) -> &'static str {
        match self {
            VersionOp::Version { .. } => VERSION_OP_TYPE,
            VersionOp::ChangeRequest { .. } => CHANGE_REQUEST_OP_TYPE,
            VersionOp::Decline { .. } => DECLINE_OP_TYPE,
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
        self.bundle().map(BlobHash::from).into_iter().collect()
    }

    /// What a version or a change request has the tool called.
    pub fn name(&self) -> Option<&str> {
        match self {
            VersionOp::Version { name, .. } | VersionOp::ChangeRequest { name, .. } => Some(name),
            VersionOp::Decline { .. } => None,
        }
    }

    /// The operation it answers or was made on, which it builds on: it is
    /// validated once that one is.
    pub fn refers_to(&self) -> Option<OpHash> {
        match self {
            VersionOp::Version { accepts, .. } => *accepts,
            VersionOp::ChangeRequest { based_on, .. } => Some(*based_on),
            VersionOp::Decline { declines } => Some(*declines),
        }
    }
}

/// Why the app's rules refuse what someone is about to publish in the
/// versions topic.
#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum VersionRejection {
    #[error("only the tool's author publishes its versions and answers change requests")]
    NotTheAuthor,
    #[error("the tool's author publishes versions, and does not ask for changes")]
    AuthorAsks,
    #[error("a tool can't be called that")]
    NotAName,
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

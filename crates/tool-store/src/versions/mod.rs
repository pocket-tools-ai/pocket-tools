//! A tool's versions: what its author publishes in the topic every tool has
//! for them. They are a graph (see `graph`), and `main` is the author's
//! branch of it: each version the author publishes is its new head. Every
//! other operation of the tool names the rules it was written under, and is
//! validated by them once a version of `main` has them.
//!
//! Anyone else who has the tool can ask for a change there: a change request
//! is a version of theirs, for the author to take in. It says nothing of
//! what changed in words: those would be a stranger's, so the author's own
//! side says what changed. It stays open until it is part of `main`, or the
//! author declines it.
//!
//! An operation carries every version it leads to that `main` hasn't got, so
//! the author's log alone tells the whole of `main`, whoever made it.
//!
//! The rules of this topic are the app's own, the same for every tool and
//! every version of it: only the author moves `main` and declines requests,
//! and only others ask for changes.

pub mod graph;
pub mod store;

use serde::{Deserialize, Serialize};
use tool::{Author, BlobHash, BundleHash, OpHash};

pub use graph::{Version, VersionGraph};
pub use store::{VersionsStore, WantedBundle};

/// What the tool's author publishes in the versions topic.
pub const VERSION_OP_TYPE: &str = "version";
/// What anyone else publishes there.
pub const CHANGE_REQUEST_OP_TYPE: &str = "change-request";
/// What the author publishes there to turn a change request down.
pub const DECLINE_OP_TYPE: &str = "decline";

/// A change someone asks the tool's author for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeRequest {
    /// The operation that asks for it.
    pub hash: OpHash,
    /// Who asks.
    pub author: Author,
    pub timestamp: u64,
    /// What it asks `main` to take in, with the versions that lead to it.
    pub carried: Carried,
    /// The last version it had in common with `main` before `main` took it
    /// in, if it did: what it changes is what it changes from this one.
    pub base: Version,
    /// As this device has seen the author's answers.
    pub state: RequestState,
}

impl ChangeRequest {
    /// The version it asks for.
    pub fn version(&self) -> &Version {
        self.carried.head()
    }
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

/// A version, and before it those that lead to it from `main`: never empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Version>", into = "Vec<Version>")]
pub struct Carried {
    before: Vec<Version>,
    head: Version,
}

impl Carried {
    pub fn new(before: Vec<Version>, head: Version) -> Self {
        Carried { before, head }
    }

    /// The version all the others lead to.
    pub fn head(&self) -> &Version {
        &self.head
    }

    pub fn iter(&self) -> impl Iterator<Item = &Version> {
        self.before.iter().chain([&self.head])
    }
}

impl From<Version> for Carried {
    fn from(head: Version) -> Self {
        Carried::new(Vec::new(), head)
    }
}

#[derive(thiserror::Error, Debug)]
#[error("it carries no version")]
pub struct CarriesNothing;

impl TryFrom<Vec<Version>> for Carried {
    type Error = CarriesNothing;

    fn try_from(mut versions: Vec<Version>) -> Result<Self, CarriesNothing> {
        let head = versions.pop().ok_or(CarriesNothing)?;
        Ok(Carried::new(versions, head))
    }
}

impl From<Carried> for Vec<Version> {
    fn from(carried: Carried) -> Self {
        let mut versions = carried.before;
        versions.push(carried.head);
        versions
    }
}

/// What is published in the versions topic: the whole of what an operation
/// there says, which is how it travels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionOp {
    /// The tool's author moves `main` to a version that comes from the one
    /// it was at.
    Version(Carried),
    /// Anyone else asks `main` to take in a version of theirs.
    ChangeRequest(Carried),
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
            VersionOp::Version(_) => VERSION_OP_TYPE,
            VersionOp::ChangeRequest(_) => CHANGE_REQUEST_OP_TYPE,
            VersionOp::Decline { .. } => DECLINE_OP_TYPE,
        }
    }

    pub fn carried(&self) -> Option<&Carried> {
        match self {
            VersionOp::Version(carried) | VersionOp::ChangeRequest(carried) => Some(carried),
            VersionOp::Decline { .. } => None,
        }
    }

    /// The bundle of the version it leads to, which travels with it as its
    /// one blob. Those of the versions before it stay where they were made.
    pub fn bundle(&self) -> Option<BundleHash> {
        self.carried().map(|carried| carried.head().bundle)
    }

    pub fn blobs(&self) -> Vec<BlobHash> {
        self.bundle().map(BlobHash::from).into_iter().collect()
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
    #[error("it does not come from a version of the tool that this device has")]
    NotFromMain,
    #[error("it carries versions that do not lead to the one it names")]
    CarriesOthers,
    #[error("a version its author publishes comes from the one before it")]
    LeavesMain,
    #[error("a tool begins with one version, made from no other")]
    NotABeginning,
    #[error("it answers something that is not a waiting change request")]
    AnswersNothing,
    #[error("a tool's first version has the rules its genesis names, and these are others")]
    NotTheGenesisRules,
    #[error(
        "these rules were the tool's before and were replaced: they can't come back as they were"
    )]
    RulesCameBack,
}

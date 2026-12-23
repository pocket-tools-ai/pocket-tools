//! A tool's versions, in the topic every tool has for them, as Git keeps
//! commits (see `graph`): each version is an operation of its own, and the
//! others name one by its hash. The author's branch is `main`, and each
//! version its head has been at is one the author published. Every other
//! operation of the tool names the rules it was written under, and is
//! validated by them once `main` has had them.
//!
//! Anyone else who has the tool can ask for a change there: they publish a
//! version of theirs, with those it comes from, and a change request that
//! names it. It says nothing of what changed in words: those would be a
//! stranger's, so the author's own side says what changed. It stays open
//! until `main` has its version, or the author declines it.
//!
//! The rules of this topic are the app's own, the same for every tool and
//! every version of it: only the author moves `main` and declines requests,
//! and only others ask for changes.

pub mod graph;
pub mod store;

use serde::{Deserialize, Serialize};
use tool::{Author, OpHash, VersionHash};

pub use graph::{Version, VersionGraph};
pub use store::{VersionsStore, WantedBundle};

/// A version, which anyone publishes in the versions topic.
pub const VERSION_OP_TYPE: &str = "version";
/// What the tool's author publishes there to move `main` to a version.
pub const SET_BRANCH_HEAD_OP_TYPE: &str = "set-branch-head";
/// What anyone else publishes there to have `main` take a version in.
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
    /// What it asks `main` to take in.
    pub version: Version,
    /// The last version it had in common with `main` before `main` took it
    /// in, if it did: what it changes is what it changes from this one.
    pub base: Version,
    /// It comes from what someone else asks for too, which accepting it
    /// would close.
    pub takes_in_others: bool,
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

/// A line of versions that moves on: its head is the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Branch {
    /// The tool's, which only its author moves.
    Main,
}

/// What is published in the versions topic: the whole of what an operation
/// there says, which is how it travels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionOp {
    /// Nobody runs it for being here: it is there to be named.
    Version(Version),
    /// The tool's author moves `main` to a version that comes from the one
    /// it was at.
    SetBranchHead {
        branch: Branch,
        version: VersionHash,
    },
    /// Anyone else asks `main` to take a version in.
    ChangeRequest { version: VersionHash },
    /// The author turns a change request down.
    Decline { change_request: OpHash },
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
            VersionOp::SetBranchHead { .. } => SET_BRANCH_HEAD_OP_TYPE,
            VersionOp::ChangeRequest { .. } => CHANGE_REQUEST_OP_TYPE,
            VersionOp::Decline { .. } => DECLINE_OP_TYPE,
        }
    }

    /// The versions it names, which it waits for.
    pub fn names(&self) -> &[VersionHash] {
        match self {
            VersionOp::Version(version) => &version.parents,
            VersionOp::SetBranchHead { version, .. } | VersionOp::ChangeRequest { version } => {
                std::slice::from_ref(version)
            }
            VersionOp::Decline { .. } => &[],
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
    #[error("it names a version that this device doesn't have")]
    UnknownVersion,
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

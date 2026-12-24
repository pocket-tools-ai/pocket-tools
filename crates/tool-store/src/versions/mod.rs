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
//! The author's log is enough to follow `main`: it names only versions that
//! are in it, so taking someone's version in copies it there. It is the same
//! version, whoever publishes it. Otherwise whoever lacked that person's log
//! could read nothing the author published from then on.
//!
//! The rules of this topic are the app's own, the same for every tool and
//! every version of it: only the author moves `main` and declines requests,
//! and only others ask for changes.

pub mod graph;
pub mod store;

use serde::{Deserialize, Serialize};
use tool::{Author, OpHash, VersionHash};

pub use graph::{BranchHistory, MAX_PARENTS, Version, VersionGraph};
pub use store::{VersionsStore, WantedBundle};

pub const VERSION_OP_TYPE: &str = "version";
pub const SET_BRANCH_HEAD_OP_TYPE: &str = "set-branch-head";
pub const CHANGE_REQUEST_OP_TYPE: &str = "change-request";
pub const DECLINE_OP_TYPE: &str = "decline";

/// A change someone asks the tool's author for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeRequest {
    /// The operation that asks for it.
    pub hash: OpHash,
    /// Who asks.
    pub author: Author,
    pub timestamp: u64,
    pub version: Version,
    /// What it changes is what differs from this one.
    pub merge_base: Version,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Branch {
    Main,
}

/// What is published in the versions topic: the whole of what an operation
/// there says, which is how it travels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionOp {
    /// Nobody runs it until something else names it.
    Version(Version),
    /// Only from the tool's author, to a descendant of the head before.
    SetBranchHead {
        branch: Branch,
        version: VersionHash,
    },
    /// From anyone else, for the author to merge into `main`.
    ChangeRequest { version: VersionHash },
    /// Only from the tool's author.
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

    /// At most `MAX_PARENTS`, however many it has: one with more is refused.
    pub fn referenced_versions(&self) -> &[VersionHash] {
        match self {
            VersionOp::Version(version) => {
                &version.parents[..version.parents.len().min(MAX_PARENTS)]
            }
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
    #[error("a version comes from one other or puts two together")]
    TooManyParents,
    #[error("a version its author publishes comes from the one before it")]
    NotADescendantOfMain,
    #[error("only the tool's author publishes a version made from no other")]
    RootNotByTheAuthor,
    #[error("the first version of a tool is made from no other")]
    FirstVersionHasParents,
    #[error("it does not come from any version the tool's author published")]
    NotADescendantOfTheFirstVersion,
    #[error("it answers something that is not a waiting change request")]
    AnswersNothing,
    #[error("a tool's first version has the rules its genesis names, and these are others")]
    NotTheGenesisRules,
    #[error(
        "these rules were the tool's before and were replaced: they can't come back as they were"
    )]
    RulesCameBack,
}

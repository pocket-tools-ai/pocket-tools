//! A tool's versions, kept as Git keeps commits. The author's branch is `main`:
//! each version its head has been at is one the author published. Anyone else
//! publishes versions too, and asks for one with a change request.
//!
//! `main` names only versions in the author's own log, so taking someone's
//! version in copies it there: otherwise whoever lacked that person's log could
//! read nothing the author published from then on.
//!
//! The rules of this topic are the app's own, the same for every tool.

pub mod graph;
pub mod store;

use serde::{Deserialize, Serialize};
use tool::{Author, OpHash, VersionHash};

pub use graph::{BranchHistory, MAX_PARENTS, Version, VersionGraph};
pub use store::{NeededBundle, VersionsStore};

pub const VERSION_OP_TYPE: &str = "version";
pub const SET_BRANCH_HEAD_OP_TYPE: &str = "set-branch-head";
pub const CHANGE_REQUEST_OP_TYPE: &str = "change-request";
/// A few words, to name the request in a list.
pub const MAX_TITLE_CHARS: usize = 80;
/// A few sentences: what the person asked for, not a document.
pub const MAX_SUMMARY_CHARS: usize = 2000;
pub const DECLINE_OP_TYPE: &str = "decline";
pub const WITHDRAW_OP_TYPE: &str = "withdraw";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeRequest {
    pub hash: OpHash,
    pub author: Author,
    pub timestamp: u64,
    pub title: String,
    pub summary: String,
    pub version: Version,
    pub merge_base: Version,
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
    Withdrawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Branch {
    Main,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionOp {
    Version(Version),
    SetBranchHead {
        branch: Branch,
        version: VersionHash,
    },
    /// `title` and `summary` are the words of whoever asks, so they are shown
    /// as theirs.
    ChangeRequest {
        version: VersionHash,
        title: String,
        summary: String,
    },
    Decline {
        change_request: OpHash,
    },
    /// Only by whoever asked, also once the request is answered: devices must
    /// agree whichever arrives first, so one already accepted stays accepted.
    Withdraw {
        change_request: OpHash,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedVersionOp {
    pub hash: OpHash,
    pub author: Author,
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
            VersionOp::Withdraw { .. } => WITHDRAW_OP_TYPE,
        }
    }

    /// At most `MAX_PARENTS`, however many it has: one with more is refused.
    pub fn referenced_versions(&self) -> &[VersionHash] {
        match self {
            VersionOp::Version(version) => {
                &version.parents[..version.parents.len().min(MAX_PARENTS)]
            }
            VersionOp::SetBranchHead { version, .. } | VersionOp::ChangeRequest { version, .. } => {
                std::slice::from_ref(version)
            }
            VersionOp::Decline { .. } | VersionOp::Withdraw { .. } => &[],
        }
    }
}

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
    #[error("only whoever asked for a change withdraws it")]
    NotWhoAsked,
    #[error("a change request's title is longer than {MAX_TITLE_CHARS} characters")]
    TitleTooLong,
    #[error("a change request's summary is longer than {MAX_SUMMARY_CHARS} characters")]
    SummaryTooLong,
    #[error("a tool's first version has the rules its genesis names, and these are others")]
    NotTheGenesisRules,
    #[error(
        "these rules were the tool's before and were replaced: they can't come back as they were"
    )]
    RulesCameBack,
}

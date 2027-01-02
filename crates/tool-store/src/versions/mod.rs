//! A tool's versions, kept as Git keeps commits. The authors' branch is `main`:
//! each version its head has been at is one they published. Anyone else
//! publishes versions too, and asks for one with a change request.
//!
//! An author moves `main` only to a version whose whole past is in their own
//! log, so taking someone's version in copies it there: otherwise whoever lacked
//! that person's log could read nothing the author published from then on.
//!
//! The rules of this topic are the app's own, the same for every tool.

pub mod graph;
pub mod main_history;
pub mod store;

use serde::{Deserialize, Serialize};
use tool::{Author, BlobHash, OpHash, VersionHash};

pub use graph::{BranchHistory, MAX_PARENTS, Version, VersionGraph};
pub use main_history::{MainHistory, PublishedVersion, RulesHistory};
pub use store::{NeededBundle, VersionsStore, has_waiting_change_request_in, tool_authors_in};

pub const VERSION_OP_TYPE: &str = "version";
pub const SET_BRANCH_HEAD_OP_TYPE: &str = "set-branch-head";
pub const CHANGE_REQUEST_OP_TYPE: &str = "change-request";
/// A few words, to name the request in a list.
pub const MAX_TITLE_CHARS: usize = 80;
/// A few sentences: what the person asked for, not a document.
pub const MAX_SUMMARY_CHARS: usize = 2000;
pub const DECLINE_OP_TYPE: &str = "decline";
pub const WITHDRAW_OP_TYPE: &str = "withdraw";
pub const START_AUTHORS_GROUP_OP_TYPE: &str = "start-authors-group";
pub const AUTHOR_PROFILE_OP_TYPE: &str = "author-profile";
pub const ASK_TO_BE_AUTHOR_OP_TYPE: &str = "ask-to-be-author";
pub const DECLINE_AUTHOR_OP_TYPE: &str = "decline-author";
pub const MAX_NAME_CHARS: usize = 80;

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
        /// The newest that others had published, for whoever publishes this one.
        /// What they published before themselves goes without saying.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        takes_place_of: Vec<VersionHash>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        seen_author_changes: Vec<OpHash>,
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
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        seen_author_changes: Vec<OpHash>,
    },
    /// Only by whoever asked, also once the request is answered: devices must
    /// agree whichever arrives first, so one already accepted stays accepted.
    Withdraw {
        change_request: OpHash,
    },
    /// Only by whoever made the tool, who is its only author until then. The first
    /// one counts.
    StartAuthorsGroup {
        creation: OpHash,
    },
    /// For the rest to know who is who.
    AuthorProfile(Profile),
    AskToBeAuthor(Profile),
    DeclineAuthor {
        request: OpHash,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        seen_author_changes: Vec<OpHash>,
    },
}

/// As whoever it is of says: nobody checks that it is them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// A JPEG.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<BlobHash>,
}

/// Someone who asks to publish the tool's versions too. They are let in by being
/// added to its authors, and nothing else says so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorRequest {
    pub hash: OpHash,
    pub author: Author,
    pub timestamp: u64,
    pub profile: Profile,
    pub is_declined: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceivedVersionOp {
    pub hash: OpHash,
    pub author: Author,
    pub seq: u64,
    pub timestamp: u64,
    /// By what they had seen of the tool's authors, for what only an author does.
    pub is_by_an_author: bool,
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
            VersionOp::StartAuthorsGroup { .. } => START_AUTHORS_GROUP_OP_TYPE,
            VersionOp::AuthorProfile(_) => AUTHOR_PROFILE_OP_TYPE,
            VersionOp::AskToBeAuthor(_) => ASK_TO_BE_AUTHOR_OP_TYPE,
            VersionOp::DeclineAuthor { .. } => DECLINE_AUTHOR_OP_TYPE,
        }
    }

    /// Of the changes of the tool's authors, which the author of this had seen. None
    /// for what anyone may do.
    pub fn seen_author_changes(&self) -> Option<&[OpHash]> {
        match self {
            VersionOp::SetBranchHead {
                seen_author_changes,
                ..
            }
            | VersionOp::Decline {
                seen_author_changes,
                ..
            }
            | VersionOp::DeclineAuthor {
                seen_author_changes,
                ..
            } => Some(seen_author_changes),
            _ => None,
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
            VersionOp::Decline { .. }
            | VersionOp::Withdraw { .. }
            | VersionOp::StartAuthorsGroup { .. }
            | VersionOp::AuthorProfile(_)
            | VersionOp::AskToBeAuthor(_)
            | VersionOp::DeclineAuthor { .. } => &[],
        }
    }
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum VersionRejection {
    #[error("only the tool's authors publish its versions and answer requests")]
    NotAnAuthor,
    #[error("only whoever made the tool starts the group of its authors")]
    NotItsMaker,
    #[error("it names a version that this device doesn't have")]
    UnknownVersion,
    #[error("a version comes from one other or puts two together")]
    TooManyParents,
    #[error("a version its authors publish comes from those whose place it takes")]
    NotADescendantOfMain,
    #[error("the first version of a tool is made from no other")]
    FirstVersionHasParents,
    #[error("it does not come from any version the tool's authors published")]
    NotADescendantOfTheFirstVersion,
    #[error("what the version comes from is not all in its author's own log")]
    HistoryNotInItsLog,
    #[error("a name is longer than {MAX_NAME_CHARS} characters")]
    NameTooLong,
    #[error("it answers something that is not a waiting request")]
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

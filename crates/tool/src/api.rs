//! What a tool is answered through the tool API, as it reads it. The calls
//! themselves are `tool_store::api`'s to say.

use serde::{Deserialize, Serialize};

use crate::{Author, BlobHash, LogId, Op, TopicId};

// A log is named by its id, never by its author: an author has one log in a
// topic today, and may come to have several.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TopicLog {
    pub log_id: LogId,
    pub author: Author,
    pub length: u64,
}

impl TopicLog {
    pub fn of_author(author: Author, length: u64) -> Self {
        TopicLog {
            log_id: LogId::of_author(author),
            author,
            length,
        }
    }
}

// The tool is told how long a grown log is now, not what is new in it: it
// reads those it lacks with `getLog`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewOperations {
    pub topic_id: TopicId,
    pub log_id: LogId,
    pub author: Author,
    pub length: u64,
}

impl LoggedOp {
    pub fn at(position: u64, op: Op) -> Self {
        LoggedOp {
            log_id: LogId::of_author(op.written.author),
            position,
            op,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LoggedOp {
    #[serde(flatten)]
    pub op: Op,
    pub log_id: LogId,
    pub position: u64,
}

// Each level has all a lower one has.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Read,
    Write,
    Manage,
}

impl Access {
    pub fn may_write(self) -> bool {
        self >= Access::Write
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct Member {
    pub member: Author,
    pub access: Access,
}

// Only who is in a private topic may read what its operations name, so a
// blob there must have been encrypted for it.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error(
    "the blob {0} was not stored for this private topic: store it with storeBlob(bytes, mime, {{ topic }})"
)]
pub struct NotStoredForPrivateTopic(pub BlobHash);

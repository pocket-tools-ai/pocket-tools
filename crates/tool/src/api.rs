//! What a tool is answered through the tool API, as it reads it. The calls
//! themselves are `tool_store::api`'s to say.

use serde::{Deserialize, Serialize};

use crate::{Author, BlobHash, LogId, Op, TopicId};

/// Everything one author published in a topic that the rules accepted,
/// oldest first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Log {
    pub author: Author,
    pub ops: Vec<Op>,
}

/// One log of a topic, and how many valid operations it holds. An author
/// has one log in a topic today, and may come to have several: a log is
/// named by its id, never by its author.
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

/// What a tool is told when a log has new operations: how long it is now.
/// The tool reads those it lacks with `getLog`.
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
            log_id: LogId::of_author(op.author),
            position,
            op,
        }
    }
}

/// An operation with where it sits: its log, and its position there, from 0.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LoggedOp {
    #[serde(flatten)]
    pub op: Op,
    pub log_id: LogId,
    pub position: u64,
}

/// What someone in a private topic may do there, each level with all a
/// lower one has.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, specta::Type,
)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Holds the topic's operations without reading them: no tool gives it.
    #[serde(skip_deserializing)]
    Pull,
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

/// Why an operation in a private topic is refused when it names a blob that
/// was not encrypted for that topic.
pub fn not_stored_for_private_topic(blob: &BlobHash) -> String {
    format!(
        "the blob {blob} was not stored for this private topic: store it with storeBlob(bytes, mime, {{ topic }})"
    )
}

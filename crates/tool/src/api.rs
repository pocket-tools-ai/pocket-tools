//! What a tool is answered through the tool API, as it reads it. The calls
//! themselves are `tool_store::api`'s to say.

use serde::{Deserialize, Serialize};

use crate::{BlobHash, Op};

/// Everything one author published in a topic that the rules accepted,
/// oldest first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Log {
    pub author: String,
    pub ops: Vec<Op>,
}

/// One log of a topic, and how many valid operations it holds. An author
/// has one log in a topic today, and may come to have several: a log is
/// named by its id, never by its author.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicLog {
    pub log_id: String,
    pub author: String,
    pub length: u64,
}

impl TopicLog {
    pub fn of_author(author: &str, length: u64) -> Self {
        TopicLog {
            log_id: author.to_string(),
            author: author.to_string(),
            length,
        }
    }
}

/// Whose log it is. An author has one log in a topic for now, so the log's
/// id is the author's.
pub fn log_author(log_id: &str) -> &str {
    log_id
}

/// What a tool is told when a log has new operations: how long it is now.
/// The tool reads those it lacks with `getLog`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewOperations {
    pub topic_id: String,
    pub log_id: String,
    pub author: String,
    pub length: u64,
}

impl LoggedOp {
    pub fn at(position: u64, op: Op) -> Self {
        LoggedOp {
            log_id: op.author.clone(),
            position,
            op,
        }
    }
}

/// An operation with where it sits: its log, and its position there, from 0.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggedOp {
    #[serde(flatten)]
    pub op: Op,
    pub log_id: String,
    pub position: u64,
}

/// Someone in a private topic, and what they may do there: "read", "write"
/// or "manage".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Member {
    pub member: String,
    pub access: String,
}

/// Why an operation in a private topic is refused when it names a blob that
/// was not encrypted for that topic.
pub fn not_stored_for_private_topic(blob: &BlobHash) -> String {
    format!(
        "the blob {blob} was not stored for this private topic: store it with storeBlob(bytes, mime, {{ topic }})"
    )
}

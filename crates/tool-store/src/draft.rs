//! What this device is about to publish in one of the tool's own topics,
//! before it is signed: once an operation is in its author's log it can't
//! be taken back, and everything they write after a refused one is refused
//! too.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId};

use crate::{
    ReceivedOp, Rejection, StoreError, ToolStore,
    operations::{SeenOps, queries},
    topics, versions,
};

/// An operation the tool's rules accept from its author, with everything
/// they sign but who they are and its place in their log, which come with
/// the signature, as its hash does.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The topic's heads on this device, which it builds on.
    pub deps: Vec<OpHash>,
    /// The one the rules saw: signed with another, an operation they
    /// accepted here could be one they refuse everywhere else.
    pub timestamp: u64,
    pub op_type: String,
    pub payload: Value,
    pub blobs: Vec<BlobHash>,
    /// Those of the bundle this device runs.
    pub rules: RulesHash,
}

impl Draft {
    pub fn signed(self, hash: OpHash, author: Author, seq: u64) -> ReceivedOp {
        ReceivedOp {
            seq,
            deps: self.deps,
            op: Op {
                hash,
                author,
                timestamp: self.timestamp,
                op_type: self.op_type,
                payload: self.payload,
                blobs: self.blobs,
                rules: self.rules,
            },
        }
    }
}

impl ToolStore {
    /// Refused unless the tool's rules accept it from `author`, and until
    /// the tool's author has published a version with the rules it is
    /// written under.
    /// Whatever the payload refers to is valid on this device, so it is
    /// seen through the heads the draft builds on.
    pub fn draft(
        &self,
        topic: &TopicId,
        author: &Author,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<Draft, StoreError> {
        let database = self.database.lock();
        let connection = &database.connection;
        let topic_type = topics::topic_type(connection, topic)?
            .ok_or_else(|| StoreError::UnknownTopic(topic.to_string()))?;
        if !versions::store::can_write(connection, self.tool())? {
            return Err(StoreError::NoVersion);
        }
        let deps = queries::heads(connection, topic)?;
        let not_signed_yet = Op {
            hash: OpHash::NOT_SIGNED_YET,
            author: *author,
            timestamp: now_micros(),
            op_type: op_type.to_string(),
            payload,
            blobs,
            rules: self.tool().rules_hash(),
        };
        let seen = queries::seen_from_heads(connection, topic)?;
        let seen_ops = SeenOps {
            connection,
            topic,
            seen: &seen,
        };
        self.tool()
            .validate(&topic_type, &not_signed_yet, &seen_ops)
            .map_err(Rejection::from)?;
        let Op {
            timestamp,
            op_type,
            payload,
            blobs,
            rules,
            ..
        } = not_signed_yet;
        Ok(Draft {
            deps,
            timestamp,
            op_type,
            payload,
            blobs,
            rules,
        })
    }
}

pub(crate) fn now_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since_epoch| since_epoch.as_micros() as u64)
        .unwrap_or_default()
}

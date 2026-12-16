//! What this device is about to publish in one of the tool's own topics,
//! before it is signed: once an operation is in its author's log it can't
//! be taken back, and everything they write after a refused one is refused
//! too.

use serde_json::Value;
use tool::{Author, BlobHash, Op, OpHash, TopicId, WrittenOp};

use crate::{
    ReceivedOp, Rejection, StoreError, ToolStore,
    operations::{SeenOps, queries},
    topics, versions,
};

/// An operation the tool's rules accept from its author. What the rules
/// saw is all of it the signature does not add: signed, it is the same
/// operation to every device that validates it.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The topic's heads on this device, which it builds on.
    pub deps: Vec<OpHash>,
    pub written: WrittenOp,
}

impl Draft {
    pub fn signed(self, hash: OpHash, seq: u64, timestamp: u64) -> ReceivedOp {
        ReceivedOp {
            seq,
            deps: self.deps,
            op: Op {
                hash,
                timestamp,
                written: self.written,
            },
        }
    }
}

impl ToolStore {
    /// Refused unless the tool's rules accept it from `author`, and until
    /// the tool's author has published a version with the rules it is
    /// written under, the rules of the bundle this device runs.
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
        let written = WrittenOp {
            author: *author,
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
            .validate(&topic_type, &written, &seen_ops)
            .map_err(Rejection::from)?;
        Ok(Draft {
            deps: queries::heads(connection, topic)?,
            written,
        })
    }
}

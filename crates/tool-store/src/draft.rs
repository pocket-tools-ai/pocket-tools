//! What this device is about to publish in one of the tool's own topics,
//! before it is signed: once an operation is in its author's log it can't
//! be taken back, and everything they write after a refused one is refused
//! too.

use serde_json::Value;
use tool::{Author, BlobHash, TopicId, WrittenOp};

use crate::{
    Rejection, StoreError, ToolStore,
    operations::{ReadableOps, readable_under},
    topics, versions,
};

impl ToolStore {
    /// Refused unless the tool's rules accept it from `author`, and until
    /// the tool's author has published a version with the rules it is
    /// written under, the rules of the bundle this device runs. What the
    /// rules saw is all of it the signature does not add: signed, it is the
    /// same operation to every device that validates it.
    // Nothing waits here: what this device can't answer for, the rules
    // would judge otherwise once it arrives, so the draft is refused.
    pub fn draft(
        &self,
        topic: &TopicId,
        author: &Author,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<WrittenOp, StoreError> {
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
        let rules_oldest_first =
            versions::store::rules_in_order(connection, self.tool().genesis())?;
        let readable_ops = ReadableOps {
            connection,
            topic,
            readable_rules: readable_under(&rules_oldest_first, &written.rules),
        };
        self.tool()
            .validate(&topic_type, &written, &readable_ops)?
            .map_err(Rejection::from)?;
        Ok(written)
    }
}

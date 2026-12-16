//! What this device is about to publish in one of the tool's own topics,
//! before it is signed: once an operation is in its author's log it can't
//! be taken back, and everything they write after a refused one is refused
//! too.

use serde_json::Value;
use tool::{Author, BlobHash, TopicId, WrittenOp};

use crate::{
    Rejection, Status, StoreError, ToolStore,
    error::OwnPreviousOp,
    held::Verdict,
    operations::{ReadableOps, queries, readable_under, validate_after_previous},
    topics, versions,
};

impl ToolStore {
    /// Refused unless the tool's rules accept it from `author`, and until
    /// the tool's author has published a version with the rules it is
    /// written under, the rules of the bundle this device runs. What the
    /// rules saw is all of it the signature does not add: signed, it is the
    /// same operation to every device that validates it.
    // Nothing waits here: what this device can't answer for, the rules
    // would judge otherwise once it arrives, so the draft is refused. The
    // same goes for the author's own operation before it, which every
    // device judges before this one.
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
        let previous = queries::newest_in_log(connection, topic, author)?;
        let after_previous = match previous.as_ref().map(|previous| previous.status) {
            Some(Status::Received) => Err(OwnPreviousOp::Unjudged),
            Some(Status::Rejected) => Err(OwnPreviousOp::Refused),
            Some(Status::Valid) | None => {
                match validate_after_previous(
                    &rules_oldest_first,
                    &written.rules,
                    previous.as_ref(),
                ) {
                    Verdict::Rejected => Err(OwnPreviousOp::UnderLaterRules),
                    _ => Ok(()),
                }
            }
        };
        after_previous.map_err(Rejection::from)?;
        let readable_ops = ReadableOps::new(
            connection,
            topic,
            readable_under(&rules_oldest_first, &written.rules),
        );
        let verdict = self.tool().validate(&topic_type, &written, &readable_ops);
        readable_ops.failed()?;
        verdict?.map_err(Rejection::from)?;
        Ok(written)
    }
}

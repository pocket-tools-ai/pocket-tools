//! Checked before it is signed: an operation in its author's log can't be
//! taken back, and all they write after a refused one is refused too.

use serde_json::Value;
use tool::{Author, BlobHash, RulesVerdict, TopicId, WrittenOp};

use crate::{
    Status, StoreError, ToolStore, WriteRejection,
    error::OwnPreviousOp,
    operations::{ReadableOps, queries, validate_after_previous},
    topics,
    validation_order::Verdict,
    versions,
};

impl ToolStore {
    /// Refuses what would wait if it had arrived: what is missing may change
    /// the verdict once it comes.
    pub fn validate_op_to_write(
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
            versions::store::published_rules_oldest_first(connection, self.tool().genesis())?;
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
        after_previous.map_err(WriteRejection::from)?;
        let verdict = ReadableOps::with_readable_ops(
            connection,
            topic,
            &rules_oldest_first,
            &written.rules,
            |readable| self.tool().validate(&topic_type, &written, readable),
        )?;
        match verdict {
            RulesVerdict::Accepted => Ok(written),
            RulesVerdict::Refused(refusal) => Err(WriteRejection::from(refusal).into()),
            RulesVerdict::NamesMissingOp(missing) => Err(missing.into()),
        }
    }
}

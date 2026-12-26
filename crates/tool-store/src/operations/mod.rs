pub(crate) mod queries;
mod readable_ops;
mod validation;

use rusqlite::Connection;
use tool::{Op, Tool, TopicId};

use crate::{StoreError, topics, validation_order::validate_with_dependents};
pub(crate) use queries::StoredOp;
pub(crate) use readable_ops::ReadableOps;
pub(crate) use validation::{ToolTopicsValidator, validate_after_previous};

#[derive(Clone, Debug, PartialEq)]
pub struct ReceivedOp {
    pub seq: u64,
    pub op: Op,
}

pub(crate) fn receive(
    tool: &Tool,
    connection: &Connection,
    topic: &TopicId,
    received: &ReceivedOp,
) -> Result<Vec<StoredOp>, StoreError> {
    // Only subscribing says a topic's type, so an operation can't make it count
    // as another.
    if topics::topic_type(connection, topic)?.is_none() {
        return Err(StoreError::UnknownTopic(topic.to_string()));
    }
    if !queries::insert_received(connection, topic, received)? {
        return Ok(Vec::new());
    }
    let validator = ToolTopicsValidator::new(tool, connection)?;
    // With any other at its place in the log, if the author forked it there.
    let at_its_place =
        queries::at_place_in_log(connection, topic, &received.op.written.author, received.seq)?;
    let to_validate = at_its_place.into_iter().map(|(hash, _)| hash).collect();
    validate_with_dependents(&validator, connection, to_validate)
}

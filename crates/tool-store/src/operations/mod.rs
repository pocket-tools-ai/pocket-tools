//! Taking in the operations of the tool's own topics, whoever published
//! them and in whatever order they arrive, each validated by the tool's
//! rules once the one before it in its author's log is valid, and every
//! operation its rules name has its final status.

pub(crate) mod queries;
mod readable_ops;
mod validation;

use rusqlite::Connection;
use tool::{Op, Tool, TopicId};

use crate::{StoreError, topics, validation_order::validate_with_dependents};
pub(crate) use queries::StoredOp;
pub(crate) use readable_ops::ReadableOps;
pub(crate) use validation::{ToolTopicsValidator, validate_after_previous};

/// An operation of one of the tool's own topics as it arrives, signed: what
/// the store keeps of it. Beside what the tool sees of it, where it sits in
/// its author's log: none is validated before the one before it.
#[derive(Clone, Debug, PartialEq)]
pub struct ReceivedOp {
    /// Its position in its author's log, from 0.
    pub seq: u64,
    pub op: Op,
}

/// Gives the operations that became valid, in the order they did: this one
/// and whatever was waiting for it. One this device already has changes
/// nothing.
pub(crate) fn receive(
    tool: &Tool,
    connection: &Connection,
    topic: &TopicId,
    received: &ReceivedOp,
) -> Result<Vec<StoredOp>, StoreError> {
    // A topic is only subscribed to after working its id out from its type
    // and key, so an operation can't make a topic count as another type.
    if topics::topic_type(connection, topic)?.is_none() {
        return Err(StoreError::UnknownTopic(topic.to_string()));
    }
    if !queries::insert_received(connection, topic, received)? {
        return Ok(Vec::new());
    }
    let validator = ToolTopicsValidator::new(tool, connection)?;
    // Another already at its place in the log, if the author forked it
    // there, is looked at again with it.
    let at_its_place =
        queries::at_place_in_log(connection, topic, &received.op.written.author, received.seq)?;
    let to_validate = at_its_place.into_iter().map(|(hash, _)| hash).collect();
    validate_with_dependents(&validator, connection, to_validate)
}

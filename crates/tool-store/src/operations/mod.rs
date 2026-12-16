//! Taking in the operations of the tool's own topics, whoever published
//! them and in whatever order they arrive, each validated by the tool's
//! rules once the one before it in its author's log is valid, and every
//! operation its rules name has its final status.

pub(crate) mod queries;
mod validation;

use rusqlite::Connection;
use tool::{Op, RulesHash, Tool, TopicId};

use crate::{StoreError, held::validate_woken, topics};
pub(crate) use queries::StoredOp;
use validation::ByTheToolsRules;
pub(crate) use validation::{ReadableOps, readable_under};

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
/// and whatever was held for it. One this device already has changes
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
    let by_the_tools_rules = ByTheToolsRules::new(tool, connection)?;
    let mut woken = vec![received.op.hash];
    // Whoever named it from another topic is refused for that as soon as it
    // is here, judged or not, as on a device that had it all along.
    woken.extend(queries::waiting_in_other_topics(
        connection,
        topic,
        &received.op.hash,
    )?);
    validate_woken(&by_the_tools_rules, connection, woken)
}

/// Validates what was held for versions of the tool with these rules, which
/// have just arrived. Gives the operations that became valid, in the order
/// they did.
pub(crate) fn validate_held_naming(
    tool: &Tool,
    connection: &Connection,
    rules: &[RulesHash],
) -> Result<Vec<StoredOp>, StoreError> {
    ByTheToolsRules::new(tool, connection)?.validate_held_naming(connection, rules)
}

/// Validates what was held for rules the bundle this device runs did not
/// carry and now does: the app has come back with a newer one.
pub(crate) fn validate_held_for_the_bundle(
    tool: &Tool,
    connection: &Connection,
) -> Result<(), StoreError> {
    ByTheToolsRules::new(tool, connection)?.validate_held_naming_any_rules(connection)?;
    Ok(())
}

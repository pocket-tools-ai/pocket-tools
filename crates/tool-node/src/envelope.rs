use p2panda::operation::Header;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{BlobHash, Op, TopicId};

use crate::{StoreError, ToolNodeError, ToolStore, blobs::sync::BlobSync};

/// The body of every operation, in every topic. Author, sequence number,
/// timestamp and hash come from the signed header around it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope {
    /// The topic's heads its author had seen.
    pub deps: Vec<String>,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    /// The blobs it names, signed with the rest.
    pub blobs: Vec<tool::BlobHash>,
    /// The hash of the rules files its author wrote it under, which validate
    /// it. Empty only on a tool's versions, which the app's own rules
    /// validate.
    pub rules: String,
}

/// The operation as the store keeps it, and where it sits in its author's
/// log.
pub(crate) fn signed_op(header: &Header, envelope: Envelope) -> (u64, Op) {
    let op = Op {
        hash: header.hash().to_hex(),
        author: header.verifying_key.to_hex(),
        timestamp: header.extensions.timestamp().into(),
        op_type: envelope.op_type,
        payload: envelope.payload,
        deps: envelope.deps,
        blobs: envelope.blobs,
        rules: envelope.rules,
    };
    (u64::from(header.seq_num), op)
}

/// What `author` is about to publish in one of the tool's own topics, if
/// the tool's rules accept it: written under the rules of the bundle this
/// device runs, and refused until the author's version with those rules has
/// arrived.
pub(crate) fn draft(
    store: &ToolStore,
    author: &str,
    topic_id: &TopicId,
    op_type: &str,
    payload: Value,
    blobs: Vec<BlobHash>,
) -> Result<Envelope, StoreError> {
    let deps = store
        .operations
        .prepare(topic_id, author, op_type, &payload, &blobs)?;
    Ok(Envelope {
        deps,
        op_type: op_type.to_string(),
        payload,
        blobs,
        rules: store.tool().rules_hash().to_string(),
    })
}

/// The store takes in and validates an operation of one of the tool's own
/// topics, whoever wrote it, and the blobs it names are wanted. The same
/// operation can come more than once: when it is published and again when
/// it comes back through the topic, and again after a crash. A second time
/// changes nothing.
pub(crate) fn take_in(
    store: &ToolStore,
    blobs: &BlobSync,
    topic_id: TopicId,
    header: &Header,
    envelope: &Envelope,
) -> Result<(), ToolNodeError> {
    let (seq, op) = signed_op(header, envelope.clone());
    store.receive(&topic_id, seq, &op)?;
    blobs.received(topic_id, &op);
    Ok(())
}

pub(crate) fn p2panda_topic(topic_id: &tool::TopicId) -> p2panda::Topic {
    p2panda::Topic::from(*topic_id.as_bytes())
}

pub(crate) fn publish_error(error: impl std::fmt::Display) -> crate::ToolNodeError {
    crate::ToolNodeError::Publish(error.to_string())
}

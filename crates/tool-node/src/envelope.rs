use p2panda::operation::Header;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::Op;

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

pub(crate) fn p2panda_topic(topic_id: &tool::TopicId) -> p2panda::Topic {
    p2panda::Topic::from(*topic_id.as_bytes())
}

pub(crate) fn publish_error(error: impl std::fmt::Display) -> crate::ToolNodeError {
    crate::ToolNodeError::Publish(error.to_string())
}

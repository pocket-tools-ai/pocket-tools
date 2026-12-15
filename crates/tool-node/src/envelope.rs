use p2panda::operation::Header;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId};
use tool_store::{Draft, ReceivedOp};

use crate::{
    StoreError, ToolNodeError, ToolStore,
    p2panda_ids::{author, op_hash},
};

/// The body of every operation of the tool's own topics. Author, sequence
/// number, timestamp and hash come from the signed header around it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope {
    /// The topic's heads its author had seen.
    pub deps: Vec<OpHash>,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    /// The blobs it names, signed with the rest.
    pub blobs: Vec<tool::BlobHash>,
    /// The hash of the rules files its author wrote it under, which validate
    /// it.
    pub rules: RulesHash,
}

/// The operation as the store takes it in: what the envelope says, with
/// what its signed header says of it.
pub(crate) fn received_op(header: &Header, envelope: Envelope) -> ReceivedOp {
    ReceivedOp {
        seq: u64::from(header.seq_num),
        deps: envelope.deps,
        op: Op {
            hash: op_hash(header),
            author: author(&header.verifying_key),
            timestamp: header.extensions.timestamp().into(),
            op_type: envelope.op_type,
            payload: envelope.payload,
            blobs: envelope.blobs,
            rules: envelope.rules,
        },
    }
}

/// What `author` is about to publish in one of the tool's own topics, if
/// the tool's rules accept it: written under the rules of the bundle this
/// device runs, and refused until the author's version with those rules has
/// arrived.
pub(crate) fn draft(
    store: &ToolStore,
    author: &Author,
    topic_id: &TopicId,
    op_type: &str,
    payload: Value,
    blobs: Vec<BlobHash>,
) -> Result<Envelope, StoreError> {
    let Draft {
        deps,
        // Not signed with the rest: p2panda's publisher stamps the header
        // with its own clock as it signs, and takes no timestamp.
        timestamp: _,
        op_type,
        payload,
        blobs,
        rules,
    } = store.draft(topic_id, author, op_type, payload, blobs)?;
    Ok(Envelope {
        deps,
        op_type,
        payload,
        blobs,
        rules,
    })
}

/// The store takes in and validates an operation of one of the tool's own
/// topics, whoever wrote it. The same operation can come more than once:
/// when it is published and again when it comes back through the topic, and
/// again after a crash. A second time changes nothing.
pub(crate) fn take_in(
    store: &ToolStore,
    topic_id: TopicId,
    header: &Header,
    envelope: &Envelope,
) -> Result<(), ToolNodeError> {
    store.receive(&topic_id, &received_op(header, envelope.clone()))?;
    Ok(())
}

pub(crate) fn publish_error(error: impl std::fmt::Display) -> crate::ToolNodeError {
    crate::ToolNodeError::Publish(error.to_string())
}

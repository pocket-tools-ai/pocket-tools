use p2panda::{Hash, operation::Header};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{Author, BlobHash, Op, RulesHash, TopicId, WrittenOp};
use tool_store::{ReceivedOp, StoreError, ToolStore};

use crate::p2panda_ids::{author, op_hash};

/// Who wrote it, when and where in their log come from the signed header.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Envelope {
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    pub blobs: Vec<tool::BlobHash>,
    pub rules: RulesHash,
    /// Only in a public group: the newest changes of its members that the author
    /// had seen, which say whether they could write. In a private one, p2panda
    /// keeps it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seen_member_changes: Vec<Hash>,
}

pub(crate) fn ingest_envelope(
    store: &ToolStore,
    topic_id: &TopicId,
    envelope: &Envelope,
    signed_with: &Header,
) -> Result<(), StoreError> {
    let envelope = envelope.clone();
    let received = ReceivedOp {
        seq: u64::from(signed_with.seq_num),
        op: Op {
            hash: op_hash(signed_with),
            timestamp: signed_with.extensions.timestamp().into(),
            written: WrittenOp {
                author: author(&signed_with.verifying_key),
                op_type: envelope.op_type,
                payload: envelope.payload,
                blobs: envelope.blobs,
                rules: envelope.rules,
            },
        },
    };
    store.receive(topic_id, &received)
}

pub(crate) fn validated_envelope_to_publish(
    store: &ToolStore,
    author: &Author,
    topic_id: &TopicId,
    op_type: &str,
    payload: Value,
    blobs: Vec<BlobHash>,
) -> Result<Envelope, StoreError> {
    let WrittenOp {
        // The header says who it is by.
        author: _,
        op_type,
        payload,
        blobs,
        rules,
    } = store.validate_op_to_write(topic_id, author, op_type, payload, blobs)?;
    Ok(Envelope {
        op_type,
        payload,
        blobs,
        rules,
        seen_member_changes: Vec::new(),
    })
}

use p2panda::operation::Header;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{Author, BlobHash, Op, OpHash, RulesHash, TopicId, WrittenOp};
use tool_store::{Draft, ReceivedOp, StoreError, ToolStore};

use crate::{
    p2panda_ids::{author, op_hash},
    take_in::TakenIn,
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

impl TakenIn for Envelope {
    fn take_in(
        &self,
        store: &ToolStore,
        topic_id: &TopicId,
        signed_with: &Header,
    ) -> Result<(), StoreError> {
        let envelope = self.clone();
        let received = ReceivedOp {
            seq: u64::from(signed_with.seq_num),
            deps: envelope.deps,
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
        written:
            WrittenOp {
                // The header says who it is by, as the key that signs it.
                author: _,
                op_type,
                payload,
                blobs,
                rules,
            },
    } = store.draft(topic_id, author, op_type, payload, blobs)?;
    Ok(Envelope {
        deps,
        op_type,
        payload,
        blobs,
        rules,
    })
}

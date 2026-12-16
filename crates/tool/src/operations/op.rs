use serde::Serialize;
use serde_json::Value;

use crate::{Author, BlobHash, OpHash, RulesHash};

/// An operation of one of a tool's own topics as its page reads it. The
/// operations it builds on are not here: a tool refers to other operations
/// through the payload, so the topic's heads stay free to be encoded
/// differently or trimmed, and only the store that validates in their order
/// keeps them.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
pub struct Op {
    pub hash: OpHash,
    pub timestamp: u64,
    #[serde(flatten)]
    pub written: WrittenOp,
}

/// All a tool's rules see of an operation. Its hash and timestamp come with
/// the signature, after the author's device has asked the rules: seeing
/// them, the rules could accept there what every other device refuses.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
pub struct WrittenOp {
    pub author: Author,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    /// The blobs it names, signed with it: pictures and files a tool
    /// stored. They travel with it, and its rules see them as `op.blobs`.
    pub blobs: Vec<BlobHash>,
    /// The hash of the rules files it was written under, as its author says
    /// and as it is validated. It is how a tool tells data written under
    /// earlier rules from today's: the earlier ones are the folder names in
    /// its own `history/`.
    pub rules: RulesHash,
}

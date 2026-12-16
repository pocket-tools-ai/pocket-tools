use serde::Serialize;
use serde_json::Value;

use crate::{Author, BlobHash, OpHash, RulesHash};

// A tool refers to other operations through the payload.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
pub struct Op {
    pub hash: OpHash,
    pub timestamp: u64,
    #[serde(flatten)]
    pub written: WrittenOp,
}

// All the rules see: the hash and timestamp come with the signature, after
// the author's device has asked the rules, and seeing them the rules could
// accept there what every other device refuses.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
pub struct WrittenOp {
    pub author: Author,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    // Signed with it, so they travel with it, and the rules can require or
    // limit them.
    pub blobs: Vec<BlobHash>,
    // As its author says and as it is validated: how a tool tells data
    // written under earlier rules from today's, which are the folder names
    // in its own `history/`.
    pub rules: RulesHash,
}

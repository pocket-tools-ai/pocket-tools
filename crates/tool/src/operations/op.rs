use serde::Serialize;
use serde_json::Value;

use crate::{Author, BlobHash, OpHash, RulesHash};

#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
pub struct Op {
    pub hash: OpHash,
    pub timestamp: u64,
    #[serde(flatten)]
    pub written: WrittenOp,
}

// Without hash or timestamp: the author's device signs after asking the rules,
// so rules that saw them could accept there what other devices refuse.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
pub struct WrittenOp {
    pub author: Author,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    pub blobs: Vec<BlobHash>,
    // Those it was written under, which may be earlier ones.
    pub rules: RulesHash,
}

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::BlobHash;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub hash: String,
    pub author: String,
    pub timestamp: u64,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    // Kept from tools: they refer to other operations through the payload, so
    // the heads stay free to be encoded differently or trimmed.
    #[serde(skip)]
    pub deps: Vec<String>,
    /// The blobs it names, signed with it: pictures and files a tool
    /// stored, or a bundle in the versions topic. They travel with it, and
    /// its rules see them as `op.blobs`.
    #[serde(default)]
    pub blobs: Vec<BlobHash>,
    /// The hash of the rules files it was written under, as its author says
    /// and as it is judged. It is how a tool tells data written under earlier
    /// rules from today's: the earlier ones are the folder names in its own
    /// `history/`. Empty only on a tool's versions, which the app's own rules
    /// judge.
    pub rules: String,
}

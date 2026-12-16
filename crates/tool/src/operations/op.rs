use serde::Serialize;
use serde_json::Value;

use crate::{Author, BlobHash, OpHash, RulesHash};

/// An operation of one of a tool's own topics as the tool sees it: what its
/// rules are asked about and what its page reads. The operations it builds
/// on are not here: a tool refers to other operations through the payload,
/// so the topic's heads stay free to be encoded differently or trimmed, and
/// only the store that validates in their order keeps them.
#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
pub struct Op {
    pub hash: OpHash,
    pub author: Author,
    pub timestamp: u64,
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

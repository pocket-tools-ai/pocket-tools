use serde::{Deserialize, Serialize};
use serde_json::Value;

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
    /// The hash of the rules files this operation was judged under, which is
    /// how a tool tells data written under earlier rules from today's: the
    /// earlier ones are the folder names in its own `history/`. Empty until
    /// the version it names is known.
    #[serde(default)]
    pub rules: String,
    /// The version of the tool its author wrote it under: the hash of the
    /// tool author's version operation, as its envelope carries it.
    #[serde(skip)]
    pub rules_hash: String,
}

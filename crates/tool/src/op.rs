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
    /// Set on an operation a migration carried over from the network of an
    /// older version: who really wrote it there, and its hash there. Its
    /// signer is the tool's owner, who ran the migration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
}

/// Where a migrated operation comes from.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Origin {
    pub author: String,
    pub hash: String,
}

impl Op {
    /// The operation as rules see it, in `validate` and through `ctx.get`:
    /// a migrated one as written by its original author, its `origin` saying
    /// it was carried over.
    pub fn for_rules(&self) -> serde_json::Value {
        let mut value = serde_json::json!(self);
        value["author"] = serde_json::Value::String(self.effective_author().to_string());
        value
    }

    /// Who the rules should take as the author: the original one for an
    /// operation carried over by a migration.
    pub fn effective_author(&self) -> &str {
        self.origin
            .as_ref()
            .map_or(self.author.as_str(), |origin| origin.author.as_str())
    }
}

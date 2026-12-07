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
}

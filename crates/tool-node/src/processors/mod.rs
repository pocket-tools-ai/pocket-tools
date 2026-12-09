//! The steps every operation goes through, in order, before a tool sees it.
//! Each reads and writes only the operation's status in the shared table.

pub mod dependencies;
pub mod rules;
pub mod schema;
pub mod validation;

mod causal_past;

pub use causal_past::CausalPast;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The body of every operation, which these steps judge. Author, sequence
/// number, timestamp and hash come from the signed header around it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope {
    /// The topic's heads its author had seen.
    pub deps: Vec<String>,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    /// The version of the tool its author wrote it under: the hash of the
    /// tool author's version operation, whose rules judge it. Empty only on the
    /// version operations themselves, which the app's own rules judge.
    #[serde(default)]
    pub rules_hash: String,
}

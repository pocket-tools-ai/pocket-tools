//! The steps every operation goes through, in order, before a tool sees it.
//! Each only reads: what they decide together is written once, as the
//! operation's status, by whoever runs them.

pub mod dependencies;
pub mod rules;

mod causal_past;

pub use causal_past::CausalPast;
use serde::{Deserialize, Serialize};

/// What one step decides about an operation.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict<Rejection> {
    /// The next step may look at it.
    Ready,
    /// Something it needs has not arrived or is not final yet.
    Waiting,
    Rejected(Rejection),
}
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
    /// The blobs it names, signed with the rest.
    pub blobs: Vec<tool::BlobHash>,
    /// The hash of the rules files its author wrote it under, which judge
    /// it. Empty only on a tool's versions, which the app's own rules judge.
    pub rules: String,
}

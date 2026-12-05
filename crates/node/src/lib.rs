mod error;
mod network;
mod node;
mod notification;
pub mod processors;
mod store;
mod tool_data;

pub use error::{NodeError, Rejection};
pub use network::{AuthorLog, MailboxOperation, NetworkError, ToolNetwork};
pub use node::Node;
pub use notification::{BlobIcon, Conversation, LargeIcon, LetterTile, Notification};
pub use p2panda::Credentials;
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use store::{Store, StoreError, StoredOp};
pub use tool_data::ToolData;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub hash: String,
    pub author: String,
    pub timestamp: u64,
    #[serde(rename = "type")]
    pub op_type: String,
    pub payload: Value,
    pub deps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Topic {
    #[serde(rename = "ref")]
    pub topic_ref: String,
    pub topic_type: String,
    /// What the tool named this topic within its type; empty for the one
    /// topic of that type the whole tool shares.
    pub key: String,
}

/// The same tool, topic type and key give the same topic on every device, so
/// people find each other's data without being told where it is.
pub fn topic_ref(network: &str, topic_type: &str, key: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    for part in [network, topic_type, key] {
        // Length prefixes keep ("ab", "c") and ("a", "bc") apart.
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

/// How far an operation has come through the processors. `Valid` and
/// `Rejected` are final.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Received,
    SchemaOk,
    Valid,
    Rejected,
}

impl Status {
    pub fn is_final(self) -> bool {
        matches!(self, Status::Valid | Status::Rejected)
    }

    fn as_column(self) -> &'static str {
        match self {
            Status::Received => "received",
            Status::SchemaOk => "schema-ok",
            Status::Valid => "valid",
            Status::Rejected => "rejected",
        }
    }

    fn from_column(column: &str) -> Status {
        match column {
            "schema-ok" => Status::SchemaOk,
            "valid" => Status::Valid,
            "rejected" => Status::Rejected,
            _ => Status::Received,
        }
    }
}

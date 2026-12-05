mod node;
mod notification;
pub mod processors;
mod store;

pub use node::{Node, NodeError, Rejection, ToolData};
pub use notification::{BlobIcon, Conversation, LargeIcon, LetterTile, Notification};
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use store::{Store, StoreError, StoredOp};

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

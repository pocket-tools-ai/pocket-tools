use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;
use tool::OpForRules;

#[derive(Clone, Debug, PartialEq, Deserialize)]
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

impl Op {
    pub fn for_rules(&self) -> OpForRules<'_> {
        OpForRules {
            hash: &self.hash,
            author: &self.author,
            timestamp: self.timestamp,
            op_type: &self.op_type,
            payload: &self.payload,
        }
    }
}

// Through OpForRules, so tools see exactly the operations tool-checks makes up
// when it checks them.
impl Serialize for Op {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.for_rules().serialize(serializer)
    }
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

    pub(crate) fn as_column(self) -> &'static str {
        match self {
            Status::Received => "received",
            Status::SchemaOk => "schema-ok",
            Status::Valid => "valid",
            Status::Rejected => "rejected",
        }
    }

    pub(crate) fn from_column(column: &str) -> Status {
        match column {
            "schema-ok" => Status::SchemaOk,
            "valid" => Status::Valid,
            "rejected" => Status::Rejected,
            _ => Status::Received,
        }
    }
}

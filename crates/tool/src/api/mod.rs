mod calls;

pub use calls::{
    ApiCall, Base64, CallToOtherTools, CreateGroupOptions, CreateOperationOptions,
    ExternalPageCall, HostCall, HttpRequest, InputFile, NodeCall, ONLY_OWN_CODE_CALLS_OTHER_TOOLS,
    OneToolOptions, OwnCodeCall, StoreBlobOptions, StoreCall,
};

use serde::{Deserialize, Serialize};

use serde_json::Value;

use crate::{Author, BlobHash, LogId, Op, ToolId, TopicId};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TopicLog {
    pub log_id: LogId,
    pub author: Author,
    pub length: u64,
}

impl TopicLog {
    pub fn of_author(author: Author, length: u64) -> Self {
        TopicLog {
            log_id: LogId::of_author(author),
            author,
            length,
        }
    }
}

// Without the new operations: the tool reads those it lacks with `getLog`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GrownLog {
    pub topic_id: TopicId,
    #[serde(flatten)]
    pub log: TopicLog,
}

impl LoggedOp {
    pub fn at(position: u64, op: Op) -> Self {
        LoggedOp {
            log_id: LogId::of_author(op.written.author),
            position,
            op,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LoggedOp {
    #[serde(flatten)]
    pub op: Op,
    pub log_id: LogId,
    pub position: u64,
}

// Lowest first: `may_write` compares them.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    specta::Type,
)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    Read,
    #[default]
    Write,
    Manage,
}

impl Access {
    pub fn may_write(self) -> bool {
        self >= Access::Write
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
pub struct Member {
    pub member: Author,
    pub access: Access,
}

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error(
    "the blob {0} was not stored for this private group: store it with storeBlob(bytes, mime, {{ topic }})"
)]
pub struct NotStoredForPrivateGroup(pub BlobHash);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CalledToolResult {
    pub tool: CalledTool,
    #[serde(flatten, with = "OutputOrError")]
    pub result: Result<Value, String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CalledTool {
    pub id: ToolId,
    pub name: String,
}

#[derive(Serialize)]
#[serde(remote = "Result<Value, String>")]
enum OutputOrError {
    #[serde(rename = "output")]
    Ok(Value),
    #[serde(rename = "error")]
    Err(String),
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_result_has_an_output_or_an_error() {
        let id = ToolId::of(b"a list");
        let as_json = |result| {
            let name = "Compra".to_string();
            let tool = CalledTool { id, name };
            json!(CalledToolResult { tool, result })
        };
        let tool = json!({ "id": id, "name": "Compra" });
        assert_eq!(
            as_json(Ok(json!(["pa"]))),
            json!({ "tool": tool, "output": ["pa"] })
        );
        assert_eq!(
            as_json(Err("too slow".to_string())),
            json!({ "tool": tool, "error": "too slow" })
        );
    }
}

use crate::sandbox::{LookupError, OperationLookup, SandboxError, VALIDATE_LIMITS};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{Author, BlobHash, Op, OpTypeLookup, Tool, ToolTexts};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Notification {
    pub title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub large_icon: Option<LargeIcon>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    /// Path inside the tool to open on tap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<Conversation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum LargeIcon {
    Blob(BlobHash),
    LetterTile(LetterTile),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LetterTile {
    pub text: String,
    pub background_color: String,
    pub text_color: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Conversation {
    pub sender_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<BlobIcon>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlobIcon {
    pub blob: BlobHash,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum NotifyError {
    #[error("notify {0}")]
    Failed(SandboxError),
    #[error("notify {0}")]
    LookupError(#[from] LookupError),
    #[error("notify returned something that is not a notification: {0}")]
    NotANotification(String),
}

impl Tool {
    // Always today's notify, whatever rules the operation was written under: it
    // shows the operation and does not judge it.
    pub fn notify(
        &self,
        topic_type: &str,
        op: &Op,
        context: &dyn OperationLookup,
        me: &Author,
        texts: &ToolTexts,
    ) -> Result<Option<Notification>, NotifyError> {
        let notify = match self.op_type(&self.rules_hash(), topic_type, &op.written.op_type) {
            Ok(OpTypeLookup::DefinedByTool(declared)) => declared.notify.as_ref(),
            Ok(OpTypeLookup::GroupManagement(_, notify)) => notify,
            Err(_) => None,
        };
        let Some(notify) = notify else {
            return Ok(None);
        };
        let mut ctx_values = Map::new();
        ctx_values.insert("me".to_string(), json!(me));
        ctx_values.insert("language".to_string(), json!(texts.language));
        let translate = |_: &str, args: Vec<Value>| texts.answer_translate(&args);
        let returned = notify
            .call_with_translate(
                "notify",
                &json!(op),
                &ctx_values,
                context,
                &translate,
                VALIDATE_LIMITS,
            )?
            .map_err(NotifyError::Failed)?;
        serde_json::from_value(returned)
            .map_err(|error| NotifyError::NotANotification(error.to_string()))
    }
}

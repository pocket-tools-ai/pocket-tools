use sandbox::{HostLookups, Limits, Sandbox, SandboxError};
use serde::{Deserialize, Serialize};
use serde_json::{Map, json};

use crate::{OpForRules, OpTypeLookup, Tool};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Notification {
    pub title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub large_icon: Option<LargeIcon>,
    /// Notifications with the same thread stack as one conversation.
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
    Blob(String),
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
    pub blob: String,
}

const NOTIFY_LIMITS: Limits = Limits {
    steps: 2_000,
    memory_bytes: 32 * 1024 * 1024,
};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum NotifyError {
    #[error("notify {0}")]
    Failed(SandboxError),
    #[error("notify returned something that is not a notification: {0}")]
    NotANotification(String),
}

impl Tool {
    /// What a valid operation should show as a notification, if anything. `me`
    /// lets the tool treat this device's own operations differently.
    pub fn notify(
        &self,
        topic_type: &str,
        op: OpForRules<'_>,
        sandbox: &dyn Sandbox,
        past: &dyn HostLookups,
        me: &str,
    ) -> Result<Option<Notification>, NotifyError> {
        let declared = match self.op_type(topic_type, op.op_type) {
            Ok(OpTypeLookup::DefinedByTool(declared)) => Some(declared),
            Ok(OpTypeLookup::GroupManagement(declared)) => declared,
            Err(_) => None,
        };
        let Some(notify_source) = declared.and_then(|op_type| op_type.notify_source.as_ref())
        else {
            return Ok(None);
        };
        let mut ctx_values = Map::new();
        ctx_values.insert("me".to_string(), json!(me));
        let returned = sandbox
            .call(
                notify_source,
                "notify",
                &op.to_value(),
                &ctx_values,
                past,
                NOTIFY_LIMITS,
            )
            .map_err(NotifyError::Failed)?;
        serde_json::from_value(returned)
            .map_err(|error| NotifyError::NotANotification(error.to_string()))
    }
}

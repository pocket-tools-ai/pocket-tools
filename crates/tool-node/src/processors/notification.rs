use sandbox::{HostLookups, Limits, Sandbox, SandboxError};
use serde_json::{Map, json};
use tool::{OpTypeLookup, ToolFiles};

use crate::{Notification, Op};

pub const LIMITS: Limits = Limits {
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

/// What a valid operation should show as a notification, if anything. `me`
/// lets the tool treat this device's own operations differently.
pub fn notify(
    tool: &ToolFiles,
    sandbox: &dyn Sandbox,
    topic_type: &str,
    op: &Op,
    causal_past: &dyn HostLookups,
    me: &str,
) -> Result<Option<Notification>, NotifyError> {
    let declared = match tool.op_type(topic_type, &op.op_type) {
        Ok(OpTypeLookup::DefinedByTool(declared)) => Some(declared),
        Ok(OpTypeLookup::GroupManagement(declared)) => declared,
        Err(_) => None,
    };
    let Some(notify_source) = declared.and_then(|op_type| op_type.notify_source.as_ref()) else {
        return Ok(None);
    };
    let mut ctx_values = Map::new();
    ctx_values.insert("me".to_string(), json!(me));
    let returned = sandbox
        .call(
            notify_source,
            "notify",
            &json!(op),
            &ctx_values,
            causal_past,
            LIMITS,
        )
        .map_err(NotifyError::Failed)?;
    serde_json::from_value(returned)
        .map_err(|error| NotifyError::NotANotification(error.to_string()))
}

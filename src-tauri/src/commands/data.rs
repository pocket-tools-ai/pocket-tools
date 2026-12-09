use futures::{Stream, StreamExt};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

use super::CommandError;
use tauri_plugin_subscriptions::subscription;
use tokio_stream::wrappers::WatchStream;
use tool_node::{EphemeralMessage, Log, SpaceMember, ToolStore, Topic, TopicId};

use crate::tools::Tools;

async fn tool_store(tools: &Tools, tool_id: &str) -> Result<ToolStore, CommandError> {
    Ok(tools.node(tool_id).await?.store().clone())
}

/// Starts the tool's network; it runs until the tool is closed.
#[tauri::command]
pub async fn open_tool(tools: State<'_, Tools>, tool_id: String) -> Result<(), CommandError> {
    tools.open(&tool_id).await?;
    Ok(())
}

#[tauri::command]
pub async fn close_tool(tools: State<'_, Tools>, tool_id: String) -> Result<(), CommandError> {
    tools.close(&tool_id).await;
    Ok(())
}

#[tauri::command]
pub async fn open_topic(
    tools: State<'_, Tools>,
    tool_id: String,
    topic_type: String,
    key: String,
) -> Result<Topic, CommandError> {
    Ok(tools.node(&tool_id).await?.topic(&topic_type, &key).await?)
}

#[tauri::command]
pub async fn create_operation(
    tools: State<'_, Tools>,
    tool_id: String,
    topic: TopicId,
    op_type: String,
    payload: Value,
) -> Result<String, CommandError> {
    Ok(tools
        .node(&tool_id)
        .await?
        .publish(&topic, &op_type, payload)
        .await?)
}

/// Sends a short-lived message to whoever has the tool open on the topic.
#[tauri::command]
pub async fn send_ephemeral(
    tools: State<'_, Tools>,
    tool_id: String,
    topic: TopicId,
    message_type: String,
    payload: Value,
) -> Result<(), CommandError> {
    Ok(tools
        .node(&tool_id)
        .await?
        .send_ephemeral(&topic, &message_type, payload)
        .await?)
}

/// What the UI hears for each short-lived message an open tool receives.
pub const EPHEMERAL_EVENT: &str = "ephemeral-message";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct EphemeralEvent<'a> {
    tool_id: &'a str,
    message: &'a EphemeralMessage,
}

pub fn emit_ephemeral(app: &AppHandle, tool_id: &str, message: &EphemeralMessage) {
    let _ = app.emit(EPHEMERAL_EVENT, EphemeralEvent { tool_id, message });
}

/// The topics this device is subscribed to in the tool.
#[tauri::command]
pub async fn list_topics(
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<Vec<Topic>, CommandError> {
    Ok(tool_store(&tools, &tool_id).await?.topics()?)
}

/// Every author's log in the topic: all first, then what each added.
#[subscription]
pub async fn subscribe_to_logs(
    tools: State<'_, Tools>,
    tool_id: String,
    topic: TopicId,
) -> Result<impl Stream<Item = Result<Vec<Log>, String>> + use<>, CommandError> {
    let logs = tool_store(&tools, &tool_id).await?.watch_logs(&topic);
    Ok(logs.map(|logs| logs.map_err(|error| error.to_string())))
}

/// Starts a private topic with this device as its first member.
#[tauri::command]
pub async fn create_space(
    tools: State<'_, Tools>,
    tool_id: String,
    topic_type: String,
) -> Result<Topic, CommandError> {
    Ok(tools
        .node(&tool_id)
        .await?
        .create_space(&topic_type)
        .await?)
}

/// Subscribes to a private topic someone shared, until they add this device.
#[tauri::command]
pub async fn join_space(
    tools: State<'_, Tools>,
    tool_id: String,
    topic_type: String,
    topic: TopicId,
) -> Result<Topic, CommandError> {
    Ok(tools
        .node(&tool_id)
        .await?
        .join_space(&topic_type, topic)
        .await?)
}

/// This device's author: the id on every operation it signs, and its id as a
/// member of private topics.
#[tauri::command]
pub async fn author(tools: State<'_, Tools>, tool_id: String) -> Result<String, CommandError> {
    Ok(tools.node(&tool_id).await?.author())
}

/// What the tool may carry over into its own data: this device's operations
/// a migration left behind in an older version's network, or, in a clone,
/// the original's.
#[tauri::command]
pub async fn carried_over(
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<Vec<crate::tools::CarriedOverOp>, CommandError> {
    Ok(tools.carried_over(&tool_id).await?)
}

#[tauri::command]
pub async fn key_bundle(tools: State<'_, Tools>, tool_id: String) -> Result<String, CommandError> {
    Ok(tools.node(&tool_id).await?.key_bundle().await?)
}

/// Resolves with the id the new member has in the topic.
#[tauri::command]
pub async fn add_member(
    tools: State<'_, Tools>,
    tool_id: String,
    topic: TopicId,
    key_bundle: String,
    access: String,
) -> Result<String, CommandError> {
    Ok(tools
        .node(&tool_id)
        .await?
        .add_member(&topic, &key_bundle, &access)
        .await?)
}

#[tauri::command]
pub async fn remove_member(
    tools: State<'_, Tools>,
    tool_id: String,
    topic: TopicId,
    member: String,
) -> Result<(), CommandError> {
    Ok(tools
        .node(&tool_id)
        .await?
        .remove_member(&topic, &member)
        .await?)
}

#[subscription]
pub async fn subscribe_to_members(
    tools: State<'_, Tools>,
    tool_id: String,
    topic: TopicId,
) -> Result<impl Stream<Item = Result<Vec<SpaceMember>, String>> + use<>, CommandError> {
    let members = tools.node(&tool_id).await?.members(&topic).await?;
    Ok(WatchStream::new(members).map(Ok::<_, String>))
}

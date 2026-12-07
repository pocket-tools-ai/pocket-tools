use futures::{Stream, StreamExt};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

use super::CommandError;
use tauri_plugin_subscriptions::subscription;
use tokio_stream::wrappers::WatchStream;
use tool_node::{EphemeralMessage, Log, SpaceMember, ToolStore, Topic, TopicId};

use crate::{filesystem::FileSystem, loaded_tools::LoadedTools, open_tools::OpenTools};

async fn tool_store(open_tools: &OpenTools, tool_id: &str) -> Result<ToolStore, CommandError> {
    Ok(open_tools.get(tool_id).await?.store().clone())
}

/// Starts the tool's network; it runs until the tool is closed.
#[tauri::command]
pub async fn open_tool(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<(), CommandError> {
    open_tools.open(&files, &loaded, &tool_id).await?;
    Ok(())
}

#[tauri::command]
pub async fn close_tool(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<(), CommandError> {
    open_tools.leave(&tool_id).await;
    Ok(())
}

#[tauri::command]
pub async fn open_topic(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic_type: String,
    key: String,
) -> Result<Topic, CommandError> {
    Ok(open_tools
        .get(&tool_id)
        .await?
        .topic(&topic_type, &key)
        .await?)
}

#[tauri::command]
pub async fn create_operation(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
    op_type: String,
    payload: Value,
) -> Result<String, CommandError> {
    Ok(open_tools
        .get(&tool_id)
        .await?
        .publish(&topic, &op_type, payload)
        .await?)
}

/// Sends a short-lived message to whoever has the tool open on the topic.
#[tauri::command]
pub async fn send_ephemeral(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
    message_type: String,
    payload: Value,
) -> Result<(), CommandError> {
    Ok(open_tools
        .get(&tool_id)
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
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<Vec<Topic>, CommandError> {
    Ok(tool_store(&open_tools, &tool_id).await?.topics()?)
}

/// Every author's log in the topic: all first, then what each added.
#[subscription]
pub async fn subscribe_to_logs(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
) -> Result<impl Stream<Item = Result<Vec<Log>, String>> + use<>, CommandError> {
    let logs = tool_store(&open_tools, &tool_id).await?.watch_logs(&topic);
    Ok(logs.map(|logs| logs.map_err(|error| error.to_string())))
}

/// Starts a private topic with this device as its first member.
#[tauri::command]
pub async fn create_space(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic_type: String,
) -> Result<Topic, CommandError> {
    Ok(open_tools
        .get(&tool_id)
        .await?
        .create_space(&topic_type)
        .await?)
}

/// Subscribes to a private topic someone shared, until they add this device.
#[tauri::command]
pub async fn join_space(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic_type: String,
    topic: TopicId,
) -> Result<Topic, CommandError> {
    Ok(open_tools
        .get(&tool_id)
        .await?
        .join_space(&topic_type, topic)
        .await?)
}

/// This device's author: the id on every operation it signs, and its id as a
/// member of private topics.
#[tauri::command]
pub async fn author(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<String, CommandError> {
    Ok(open_tools.get(&tool_id).await?.author())
}

#[tauri::command]
pub async fn key_bundle(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<String, CommandError> {
    Ok(open_tools.get(&tool_id).await?.key_bundle().await?)
}

/// Resolves with the id the new member has in the topic.
#[tauri::command]
pub async fn add_member(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
    key_bundle: String,
    access: String,
) -> Result<String, CommandError> {
    Ok(open_tools
        .get(&tool_id)
        .await?
        .add_member(&topic, &key_bundle, &access)
        .await?)
}

#[tauri::command]
pub async fn remove_member(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
    member: String,
) -> Result<(), CommandError> {
    Ok(open_tools
        .get(&tool_id)
        .await?
        .remove_member(&topic, &member)
        .await?)
}

#[subscription]
pub async fn subscribe_to_members(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
) -> Result<impl Stream<Item = Result<Vec<SpaceMember>, String>> + use<>, CommandError> {
    let members = open_tools.get(&tool_id).await?.members(&topic).await?;
    Ok(WatchStream::new(members).map(Ok::<_, String>))
}

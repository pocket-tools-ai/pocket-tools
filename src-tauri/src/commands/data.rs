use std::sync::Arc;

use futures::{Stream, StreamExt};
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use serde_json::Value;
use tauri::State;
use tauri_plugin_subscriptions::subscription;
use tokio_stream::wrappers::WatchStream;
use tool_node::{Log, SpaceMember, ToolStore, Topic, TopicId};

use crate::{filesystem::FileSystem, open_tools::OpenTools, tools::LoadedTools};

async fn tool_store(open_tools: &OpenTools, tool_id: &str) -> Result<ToolStore, String> {
    Ok(open_tools.get(tool_id).await?.store().clone())
}

/// Starts the tool's network; it runs until the tool is closed.
#[tauri::command]
pub async fn open_tool(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    schema_validator: State<'_, Arc<JsonSchemaValidator>>,
    sandbox: State<'_, Arc<QuickJsSandbox>>,
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<(), String> {
    open_tools
        .open(&files, &loaded, &schema_validator, &sandbox, &tool_id)
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn close_tool(open_tools: State<'_, OpenTools>, tool_id: String) -> Result<(), String> {
    open_tools.leave(&tool_id).await;
    Ok(())
}

#[tauri::command]
pub async fn open_topic(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic_type: String,
    key: String,
) -> Result<Topic, String> {
    open_tools
        .get(&tool_id)
        .await?
        .topic(&topic_type, &key)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn create_operation(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
    op_type: String,
    payload: Value,
    refs: Vec<String>,
) -> Result<String, String> {
    open_tools
        .get(&tool_id)
        .await?
        .publish(&topic, &op_type, payload, refs)
        .await
        .map_err(|error| error.to_string())
}

#[subscription]
pub async fn subscribe_to_topics(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<impl Stream<Item = Result<Vec<Topic>, String>> + use<>, String> {
    let topics = tool_store(&open_tools, &tool_id).await?.watch_topics();
    Ok(topics.map(|topics| topics.map_err(|error| error.to_string())))
}

/// Every author's log in the topic: all first, then what each added.
#[subscription]
pub async fn subscribe_to_logs(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
) -> Result<impl Stream<Item = Result<Vec<Log>, String>> + use<>, String> {
    let logs = tool_store(&open_tools, &tool_id).await?.watch_logs(&topic);
    Ok(logs.map(|logs| logs.map_err(|error| error.to_string())))
}

/// Starts a private topic with this device as its first member.
#[tauri::command]
pub async fn create_space(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic_type: String,
) -> Result<Topic, String> {
    open_tools
        .get(&tool_id)
        .await?
        .create_space(&topic_type)
        .await
        .map_err(|error| error.to_string())
}

/// Subscribes to a private topic someone shared, until they add this device.
#[tauri::command]
pub async fn join_space(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic_type: String,
    topic: TopicId,
) -> Result<Topic, String> {
    open_tools
        .get(&tool_id)
        .await?
        .join_space(&topic_type, topic)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn key_bundle(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<String, String> {
    open_tools
        .get(&tool_id)
        .await?
        .key_bundle()
        .await
        .map_err(|error| error.to_string())
}

/// Resolves with the id the new member has in the topic.
#[tauri::command]
pub async fn add_member(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
    key_bundle: String,
    access: String,
) -> Result<String, String> {
    open_tools
        .get(&tool_id)
        .await?
        .add_member(&topic, &key_bundle, &access)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn remove_member(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
    member: String,
) -> Result<(), String> {
    open_tools
        .get(&tool_id)
        .await?
        .remove_member(&topic, &member)
        .await
        .map_err(|error| error.to_string())
}

#[subscription]
pub async fn subscribe_to_members(
    open_tools: State<'_, OpenTools>,
    tool_id: String,
    topic: TopicId,
) -> Result<impl Stream<Item = Result<Vec<SpaceMember>, String>> + use<>, String> {
    let members = open_tools
        .get(&tool_id)
        .await?
        .members(&topic)
        .await
        .map_err(|error| error.to_string())?;
    Ok(WatchStream::new(members).map(Ok::<_, String>))
}

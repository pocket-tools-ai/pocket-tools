use futures::Stream;
use node::{Node, Op, ToolData, Topic};
use serde_json::Value;
use tauri::State;
use tauri_plugin_subscriptions::subscription;

use crate::{filesystem::FileSystem, networks::OpenNetworks, tools::LoadedTools};

fn tool_data(loaded: &LoadedTools, node: &Node, tool_id: &str) -> Result<ToolData, String> {
    let tool = loaded.get(tool_id).map_err(|error| error.to_string())?;
    Ok(node.tool(tool))
}

/// Starts the tool's network; it runs until the tool is closed.
#[tauri::command]
pub async fn open_tool(
    files: State<'_, FileSystem>,
    node: State<'_, Node>,
    loaded: State<'_, LoadedTools>,
    networks: State<'_, OpenNetworks>,
    tool_id: String,
) -> Result<(), String> {
    networks.open(&files, &node, &loaded, &tool_id).await?;
    Ok(())
}

#[tauri::command]
pub async fn close_tool(networks: State<'_, OpenNetworks>, tool_id: String) -> Result<(), String> {
    networks.close(&tool_id).await;
    Ok(())
}

#[tauri::command]
pub async fn open_topic(
    networks: State<'_, OpenNetworks>,
    tool_id: String,
    topic_type: String,
    key: String,
) -> Result<Topic, String> {
    networks
        .get(&tool_id)
        .await?
        .topic(&topic_type, &key)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn create_operation(
    networks: State<'_, OpenNetworks>,
    tool_id: String,
    topic: String,
    op_type: String,
    payload: Value,
    refs: Vec<String>,
) -> Result<String, String> {
    networks
        .get(&tool_id)
        .await?
        .publish(&topic, &op_type, payload, refs)
        .await
        .map_err(|error| error.to_string())
}

#[subscription]
pub fn subscribe_to_topics(
    loaded: State<'_, LoadedTools>,
    node: State<'_, Node>,
    tool_id: String,
) -> Result<impl Stream<Item = Vec<Topic>> + use<>, String> {
    Ok(tool_data(&loaded, &node, &tool_id)?.topics())
}

#[subscription]
pub fn subscribe_to_authors(
    loaded: State<'_, LoadedTools>,
    node: State<'_, Node>,
    tool_id: String,
    topic: String,
) -> Result<impl Stream<Item = Vec<String>> + use<>, String> {
    Ok(tool_data(&loaded, &node, &tool_id)?.authors(&topic))
}

/// The first message is the whole log, each later one only what was added.
#[subscription]
pub fn subscribe_to_log(
    loaded: State<'_, LoadedTools>,
    node: State<'_, Node>,
    tool_id: String,
    topic: String,
    author: String,
) -> Result<impl Stream<Item = Vec<Op>> + use<>, String> {
    Ok(tool_data(&loaded, &node, &tool_id)?.log(&topic, &author))
}

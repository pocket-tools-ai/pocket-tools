use std::sync::Arc;

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tauri::State;

use crate::{
    editing::{self, EditingSessions},
    filesystem::FileSystem,
    mailbox_url,
    node::{Node, PersonalOp},
    open_tools::OpenTools,
    sharing,
    tools::{self, InstalledTool, LoadedTools, ToolDraft},
};

#[tauri::command]
pub fn list_tools(node: State<'_, Node>) -> Vec<InstalledTool> {
    node.personal().borrow().tools.clone()
}

async fn record_installed(node: &Node, tool: &InstalledTool) -> Result<(), String> {
    node.publish(PersonalOp::ToolInstalled { tool: tool.clone() })
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn create_tool(
    files: State<'_, FileSystem>,
    schema_validator: State<'_, Arc<JsonSchemaValidator>>,
    sandbox: State<'_, Arc<QuickJsSandbox>>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    node: State<'_, Node>,
    draft: ToolDraft,
) -> Result<InstalledTool, String> {
    let created = tools::create_from_template(&files, &draft).map_err(|error| error.to_string())?;
    record_installed(&node, &created).await?;
    let first_draft = editing::first_draft_request(&draft);
    // A tool whose first draft failed is still the working template, so the
    // person lands in the obrador and can ask again.
    if let Err(error) = editing::change_tool(
        &files,
        &schema_validator,
        &sandbox,
        &loaded,
        &sessions,
        &created.id,
        &first_draft,
    )
    .await
    {
        eprintln!("The first draft of {} failed: {error}", created.name);
    }
    Ok(created)
}

#[tauri::command]
pub async fn delete_tool(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    open_tools: State<'_, OpenTools>,
    node: State<'_, Node>,
    tool_id: String,
) -> Result<(), String> {
    sessions.end(&tool_id);
    open_tools.close(&tool_id).await;
    node.publish(PersonalOp::ToolRemoved {
        tool_id: tool_id.clone(),
    })
    .await
    .map_err(|error| error.to_string())?;
    let installed = node.personal().borrow().tools.clone();
    tools::uninstall(&files, &loaded, &installed, &tool_id).map_err(|error| error.to_string())
}

/// Leaves the tool's bundle on the mailbox and resolves with a link to it.
#[tauri::command]
pub async fn share_tool(loaded: State<'_, LoadedTools>, tool_id: String) -> Result<String, String> {
    let url = mailbox_url().ok_or("there is no mailbox to share through")?;
    let bundle = loaded
        .get(&tool_id)
        .and_then(|tool| Ok(tool.to_bundle()?))
        .map_err(|error| error.to_string())?;
    let bundle_hash = sharing::upload(&url, bundle)
        .await
        .map_err(|error| error.to_string())?;
    Ok(sharing::link(&bundle_hash))
}

/// Fetches the tool a link points to and installs it.
#[tauri::command]
pub async fn open_link(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    node: State<'_, Node>,
    link: String,
) -> Result<InstalledTool, String> {
    let url = mailbox_url().ok_or("there is no mailbox to fetch from")?;
    let bundle_hash = sharing::bundle_hash_in(&link).map_err(|error| error.to_string())?;
    let bundle = sharing::download(&url, &bundle_hash)
        .await
        .map_err(|error| error.to_string())?;
    let installed = node.personal().borrow().tools.clone();
    let tool = tools::install_bundle(&files, &loaded, &installed, &bundle)
        .map_err(|error| error.to_string())?;
    record_installed(&node, &tool).await?;
    Ok(tool)
}

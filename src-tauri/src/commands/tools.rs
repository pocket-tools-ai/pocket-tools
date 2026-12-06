use std::sync::Arc;

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tauri::State;

use super::CommandError;

use crate::{
    app_node::{AppNode, PersonalOp},
    filesystem::FileSystem,
    links,
    loaded_tools::LoadedTools,
    open_tools::OpenTools,
    tools::{self, InstalledTool},
};

#[tauri::command]
pub async fn delete_tool(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    open_tools: State<'_, OpenTools>,
    node: State<'_, AppNode>,
    tool_id: String,
) -> Result<(), CommandError> {
    open_tools.close(&tool_id).await;
    let installed = node.personal().borrow().tools.clone();
    node.publish(PersonalOp::ToolRemoved {
        tool_id: tool_id.clone(),
    })
    .await?;
    Ok(tools::uninstall(&files, &loaded, &installed, &tool_id)?)
}

/// Fetches the tool a link points to, checks it is a working tool, and
/// installs it.
#[tauri::command]
pub async fn open_link(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    schema_validator: State<'_, Arc<JsonSchemaValidator>>,
    sandbox: State<'_, Arc<QuickJsSandbox>>,
    node: State<'_, AppNode>,
    link: String,
) -> Result<InstalledTool, CommandError> {
    let zip = links::download(links::zip_url_in(&link)?).await?;
    let installed = node.personal().borrow().tools.clone();
    let tool = tools::install_zip(
        &files,
        &installed,
        &zip,
        schema_validator.inner().as_ref(),
        sandbox.inner().as_ref(),
    )?;
    node.record_installed(&tool.id, loaded.get(&tool.id)?.as_ref())
        .await?;
    Ok(tool)
}

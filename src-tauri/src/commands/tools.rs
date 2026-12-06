use std::sync::Arc;

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use serde::Serialize;
use tauri::{AppHandle, State};

use super::CommandError;

use crate::{
    app_node::{AppNode, PersonalOp},
    filesystem::FileSystem,
    links,
    loaded_tools::LoadedTools,
    open_tools::OpenTools,
    opened_files::{self, OpenedFiles},
    tools::{self, InstalledTool, PendingInstall, PendingInstalls, ToolsError},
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

/// A shared tool, checked: waiting for the person to agree to install it, or
/// installed before.
#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Prepared {
    Pending {
        pending_id: String,
        name: String,
        icon: Vec<u8>,
        icon_type: &'static str,
    },
    AlreadyInstalled {
        tool: InstalledTool,
    },
}

/// Gets the tool a link or a tool file points to, and checks it is a working
/// tool. Files are those the system opened with the app or that were dropped
/// on it.
#[tauri::command]
pub async fn prepare_install(
    app: AppHandle,
    pending: State<'_, PendingInstalls>,
    schema_validator: State<'_, Arc<JsonSchemaValidator>>,
    sandbox: State<'_, Arc<QuickJsSandbox>>,
    node: State<'_, AppNode>,
    url: String,
) -> Result<Prepared, CommandError> {
    let zip = match opened_files::tool_file_at(&url) {
        Some(file) => opened_files::read(&app, file)?,
        None => links::download(links::zip_url_in(&url)?).await?,
    };
    let checked = PendingInstall::check(&zip, schema_validator.as_ref(), sandbox.as_ref())?;
    if let Some(tool) = checked.installed_as(&node.personal().borrow().tools) {
        return Ok(Prepared::AlreadyInstalled { tool });
    }
    let manifest = &checked.tool.manifest;
    let name = manifest.name.clone();
    let icon = checked.tool.files()[&manifest.icon].clone();
    let icon_type = image_type(&manifest.icon);
    Ok(Prepared::Pending {
        pending_id: pending.keep(checked),
        name,
        icon,
        icon_type,
    })
}

fn image_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/svg+xml",
    }
}

#[tauri::command]
pub async fn install(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    pending: State<'_, PendingInstalls>,
    node: State<'_, AppNode>,
    pending_id: String,
) -> Result<InstalledTool, CommandError> {
    let checked = pending
        .take(&pending_id)
        .ok_or(ToolsError::NoSuchPendingInstall)?;
    let installed = node.personal().borrow().tools.clone();
    let tool = checked.install(&files, &installed)?;
    node.record_installed(&tool.id, loaded.get(&tool.id)?.as_ref())
        .await?;
    Ok(tool)
}

#[tauri::command]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

/// The tool files the system opened with the app since the last call.
#[tauri::command]
pub fn take_opened_files(opened: State<'_, OpenedFiles>) -> Vec<String> {
    opened.take().into_iter().map(String::from).collect()
}

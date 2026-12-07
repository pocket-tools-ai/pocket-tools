use bytes::Bytes;
use serde::Serialize;
use tauri::{AppHandle, State};

use super::CommandError;
use tool_repository::AddError;

use crate::{
    app_node::{AppNode, PersonalOp},
    filesystem::FileSystem,
    links,
    loaded_tools::LoadedTools,
    open_tools::OpenTools,
    opened_files::{self, OpenedFiles},
    sharing::Sharing,
    tools::{self, InstalledTool, PendingInstall, PendingInstalls, ToolsError},
};

#[tauri::command]
pub async fn delete_tool(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    open_tools: State<'_, OpenTools>,
    node: State<'_, AppNode>,
    sharing: State<'_, Sharing>,
    tool_id: String,
) -> Result<(), CommandError> {
    open_tools.close(&tool_id).await;
    let installed = node.personal().borrow().tools.clone();
    node.publish(PersonalOp::ToolRemoved {
        tool_id: tool_id.clone(),
    })
    .await?;
    tools::uninstall(&files, &loaded, &installed, &tool_id)?;
    // The zip goes with the last tool installed from it.
    if let Some(removed) = installed.iter().find(|tool| tool.tool_id == tool_id)
        && !installed
            .iter()
            .any(|other| other.tool_id != tool_id && other.bundle_hash == removed.bundle_hash)
    {
        sharing.repository().forget(&removed.bundle_hash).await?;
    }
    Ok(())
}

/// A shared tool, checked: waiting for the person to agree to install it, or
/// installed before.
#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Checked {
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

/// Gets the tool a link or a tool file points to, and runs every check on it,
/// the same the tool repository server runs: a tool that passes is kept, so
/// this device can serve it to others. Files are those the system opened with
/// the app or that were dropped on it.
#[tauri::command]
pub async fn check_tool(
    app: AppHandle,
    pending: State<'_, PendingInstalls>,
    sharing: State<'_, Sharing>,
    node: State<'_, AppNode>,
    url: String,
) -> Result<Checked, CommandError> {
    let zip = match opened_files::tool_file_at(&url) {
        Some(file) => opened_files::read(&app, file)?,
        None => match links::link_in(&url)? {
            links::Link::Tool(hash) => sharing.fetch(&hash).await?,
            links::Link::Zip(url) => links::download(url).await?,
        },
    };
    let mut checked = PendingInstall::check(&zip)?;
    if let Some(tool) = checked.installed_as(&node.personal().borrow().tools) {
        return Ok(Checked::AlreadyInstalled { tool });
    }
    let added = match sharing.repository().add(Bytes::from(zip)).await {
        Ok(added) => added,
        Err(AddError::Refused(report)) => return Err(ToolsError::Refused(report).into()),
        Err(error) => return Err(ToolsError::NotKept(error.to_string()).into()),
    };
    checked.newly_kept = added.new;
    let manifest = &checked.tool.manifest;
    let name = manifest.name.clone();
    let icon = checked.tool.files()[&manifest.icon].clone();
    let icon_type = image_type(&manifest.icon);
    Ok(Checked::Pending {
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
pub async fn cancel_install(
    pending: State<'_, PendingInstalls>,
    sharing: State<'_, Sharing>,
    pending_id: String,
) -> Result<(), CommandError> {
    if let Some(cancelled) = pending.take(&pending_id)
        && cancelled.newly_kept
    {
        sharing.repository().forget(cancelled.zip_hash()).await?;
    }
    Ok(())
}

/// Hands an installed tool to the tool repository server and gives the link
/// that installs it.
#[tauri::command]
pub async fn share_tool(
    node: State<'_, AppNode>,
    sharing: State<'_, Sharing>,
    tool_id: String,
) -> Result<String, CommandError> {
    let hash = node
        .personal()
        .borrow()
        .tools
        .iter()
        .find(|tool| tool.tool_id == tool_id)
        .map(|tool| tool.bundle_hash.clone())
        .ok_or(ToolsError::UnknownTool(tool_id))?;
    sharing.push(&hash).await?;
    Ok(links::share_link(&hash))
}

/// The tool files the system opened with the app since the last call.
#[tauri::command]
pub fn take_opened_files(opened: State<'_, OpenedFiles>) -> Vec<String> {
    opened.take().into_iter().map(String::from).collect()
}

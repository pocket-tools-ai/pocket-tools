use serde::Serialize;
use tauri::{AppHandle, State};

use super::CommandError;

use crate::{
    app_node::{AppNode, PersonalOp},
    blobs::Blobs,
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
    blobs: State<'_, Blobs>,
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
        blobs.forget(&removed.bundle_hash).await?;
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

/// Gets the tool a link or a tool file points to, and compiles it: its rules
/// must compile and its scenarios hold. Files are those the system opened with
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
            links::Link::ZipHash(hash) => sharing.fetch(&hash).await?,
            links::Link::ZipUrl(url) => links::download(url).await?,
        },
    };
    let checked = tauri::async_runtime::spawn_blocking(move || PendingInstall::check(&zip))
        .await
        .map_err(|error| CommandError::from(format!("checking the tool failed: {error}")))??;
    if let Some(tool) = checked.installed_as(&node.personal().borrow().tools) {
        return Ok(Checked::AlreadyInstalled { tool });
    }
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
    blobs: State<'_, Blobs>,
    pending_id: String,
) -> Result<InstalledTool, CommandError> {
    let checked = pending
        .take(&pending_id)
        .ok_or(ToolsError::NoSuchPendingInstall)?;
    let installed = node.personal().borrow().tools.clone();
    let zip = checked.zip().to_vec();
    let tool = checked.install(&files, &installed)?;
    node.record_installed(&tool.id, loaded.get(&tool.id).await?.as_ref())
        .await?;
    // Kept once installed, so sharing it hands on the same zip by the same hash.
    blobs.put(&zip).await?;
    Ok(tool)
}

#[tauri::command]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

/// Hands an installed tool to the mailbox and gives the link that installs
/// it, for a week.
#[tauri::command]
pub async fn share_tool(
    blobs: State<'_, Blobs>,
    node: State<'_, AppNode>,
    sharing: State<'_, Sharing>,
    tool_id: String,
) -> Result<String, CommandError> {
    let installation = node
        .personal()
        .borrow()
        .tools
        .iter()
        .find(|tool| tool.tool_id == tool_id)
        .cloned()
        .ok_or(ToolsError::UnknownTool(tool_id))?;
    let zip = blobs
        .read(&installation.bundle_hash)
        .await
        .ok_or(ToolsError::NoZip)?;
    let hash = sharing.share(zip).await?;
    Ok(links::share_link(&hash))
}

/// The tool files the system opened with the app since the last call.
#[tauri::command]
pub fn take_opened_files(opened: State<'_, OpenedFiles>) -> Vec<String> {
    opened.take().into_iter().map(String::from).collect()
}

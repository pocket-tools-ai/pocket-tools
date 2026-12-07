use serde::Serialize;
use tauri::{AppHandle, State};

use super::CommandError;

use crate::{
    links,
    open_tools::OpenTools,
    opened_files::{self, OpenedFiles},
    pending_installs::{self, PendingInstalls},
    sharing::Sharing,
    tools::{InstalledTool, Tools},
};

#[tauri::command]
pub async fn delete_tool(
    tools: State<'_, Tools>,
    open_tools: State<'_, OpenTools>,
    tool_id: String,
) -> Result<(), CommandError> {
    open_tools.close(&tool_id).await;
    tools.uninstall(&tool_id).await?;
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
    tools: State<'_, Tools>,
    pending: State<'_, PendingInstalls>,
    sharing: State<'_, Sharing>,
    url: String,
) -> Result<Checked, CommandError> {
    let zip = match opened_files::tool_file_at(&url) {
        Some(file) => opened_files::read(&app, file)?,
        None => match links::link_in(&url)? {
            links::Link::ZipHash(hash) => sharing.fetch(&hash).await?,
            links::Link::ZipUrl(url) => links::download(url).await?,
        },
    };
    let tool = pending_installs::compile(zip).await?;
    if let Some(tool) = tools.installed_as(&tool)? {
        return Ok(Checked::AlreadyInstalled { tool });
    }
    let name = tool.manifest.name.clone();
    let icon = tool.files()[&tool.manifest.icon].clone();
    let icon_type = image_type(&tool.manifest.icon);
    Ok(Checked::Pending {
        pending_id: pending.keep(tool),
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
    tools: State<'_, Tools>,
    pending: State<'_, PendingInstalls>,
    pending_id: String,
) -> Result<InstalledTool, CommandError> {
    let tool = pending
        .take(&pending_id)
        .ok_or("that install is no longer pending")?;
    Ok(tools.install(tool).await?)
}

#[tauri::command]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

/// Hands an installed tool to the mailbox and gives the link that installs
/// it, for a week.
#[tauri::command]
pub async fn share_tool(
    tools: State<'_, Tools>,
    sharing: State<'_, Sharing>,
    tool_id: String,
) -> Result<String, CommandError> {
    let zip = tools.zip(&tool_id).await?;
    let hash = sharing.share(zip).await?;
    Ok(links::share_link(&hash))
}

/// The tool files the system opened with the app since the last call.
#[tauri::command]
pub fn take_opened_files(opened: State<'_, OpenedFiles>) -> Vec<String> {
    opened.take().into_iter().map(String::from).collect()
}

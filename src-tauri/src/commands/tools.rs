use serde::Serialize;
use tauri::{AppHandle, State};
use tool::BundleHash;

use super::CommandError;

use crate::{
    links,
    opened_files::{self, OpenedFiles},
    pending_installs::PendingInstalls,
    sharing::Sharing,
    tools::{ChangeRequestInfo, Tools},
};

/// Removes the tool from this device, with its data, closing its window
/// first where it has one.
#[tauri::command]
pub async fn delete_tool(
    app: AppHandle,
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<(), CommandError> {
    #[cfg(desktop)]
    crate::tool_windows::close(&app, &tool_id);
    #[cfg(mobile)]
    let _ = app;
    tools.uninstall(&tool_id).await?;
    Ok(())
}

/// Shows the tool in a window of its own and answers true, where there are
/// windows; a phone answers false and shows it in the one it has.
#[tauri::command]
pub async fn show_tool_window(
    app: AppHandle,
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<bool, CommandError> {
    #[cfg(desktop)]
    {
        let tool = tools.get(&tool_id).await?;
        crate::tool_windows::show(&app, &tool_id, &tool.manifest.name).await?;
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, tools, tool_id);
        Ok(false)
    }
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
        tool_id: String,
    },
}

/// Gets the tool a link or a tool file points to, and checks it: its rules
/// must compile, and if it is someone's tool, its
/// author must have published exactly this version. Files are those the
/// system opened with the app or that were dropped on it.
#[tauri::command]
pub async fn check_tool(
    app: AppHandle,
    tools: State<'_, Tools>,
    pending: State<'_, PendingInstalls>,
    sharing: State<'_, Sharing>,
    url: String,
) -> Result<Checked, CommandError> {
    let bundle = match opened_files::tool_file_at(&url) {
        Some(file) => opened_files::read(&app, file)?,
        None => sharing.fetch(links::hash_in(&url)?).await?,
    };
    let tool = match tools.check(bundle).await? {
        Ok(tool) => tool,
        Err(tool_id) => return Ok(Checked::AlreadyInstalled { tool_id }),
    };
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
) -> Result<String, CommandError> {
    let tool = pending
        .take(&pending_id)
        .ok_or("that install is no longer pending")?;
    Ok(tools.install(tool).await?)
}

#[tauri::command]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

/// Makes sure the mailbox holds the tool and gives the link that installs
/// it, for a week.
#[tauri::command]
pub async fn share_tool(tools: State<'_, Tools>, tool_id: String) -> Result<String, CommandError> {
    let hash = tools.share(&tool_id).await?;
    Ok(links::share_link(&hash))
}

/// Writes an installed tool as a `.tool` file at `path`, for someone to open
/// with the app. Nothing leaves the device but the file.
#[tauri::command]
pub async fn save_tool_file(
    tools: State<'_, Tools>,
    tool_id: String,
    path: std::path::PathBuf,
) -> Result<(), CommandError> {
    std::fs::write(path, tools.zip(&tool_id).await?)?;
    Ok(())
}

/// The changes people asked the tool's author for that no version took in.
#[tauri::command]
pub async fn change_requests(
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<Vec<ChangeRequestInfo>, CommandError> {
    Ok(tools.change_requests(&tool_id).await?)
}

/// Takes a change request in, as the tool's author: everyone who has the
/// tool moves to it. Gives the new version's hash.
#[tauri::command]
pub async fn accept_change_request(
    tools: State<'_, Tools>,
    tool_id: String,
    change_request: String,
) -> Result<BundleHash, CommandError> {
    Ok(tools
        .accept_change_request(&tool_id, &change_request)
        .await?)
}

/// Clones the tool as a new tool of this device's, called `name`; gives the
/// clone's id.
#[tauri::command]
pub async fn clone_tool(
    tools: State<'_, Tools>,
    tool_id: String,
    name: String,
) -> Result<String, CommandError> {
    Ok(tools.clone_tool(&tool_id, &name).await?)
}

/// The tool files the system opened with the app since the last call.
#[tauri::command]
pub fn take_opened_files(opened: State<'_, OpenedFiles>) -> Vec<String> {
    opened.take().into_iter().map(String::from).collect()
}

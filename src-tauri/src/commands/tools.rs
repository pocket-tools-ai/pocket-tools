use std::collections::HashMap;

use futures::{Stream, StreamExt};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_subscriptions::subscription;
use tool::NetworkId;

use super::CommandError;

use crate::{
    links,
    opened_files::{self, OpenedFiles},
    pending_installs::PendingInstalls,
    sharing::Sharing,
    tools::{ToolChangeRequests, Tools},
};

/// Removes the tool from this device, with its data, closing its window
/// first where it has one.
#[tauri::command]
#[specta::specta]
pub async fn delete_tool(
    app: AppHandle,
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<(), CommandError> {
    #[cfg(desktop)]
    crate::tool_windows::close(&app, tool_id);
    #[cfg(mobile)]
    let _ = app;
    tools.uninstall(tool_id).await?;
    Ok(())
}

/// Tells the other windows that a tool's window, and its network, closed.
// A phone has no tool windows to close, and the interface hears the same
// events everywhere.
#[cfg_attr(mobile, allow(dead_code))]
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
pub struct ToolClosed(pub NetworkId);

/// Shows the tool in a window of its own and answers true, where there are
/// windows; a phone answers false and shows it in the one it has.
#[tauri::command]
#[specta::specta]
pub async fn show_tool_window(
    app: AppHandle,
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<bool, CommandError> {
    #[cfg(desktop)]
    {
        let tool = tools.get(tool_id).await?;
        crate::tool_windows::show(&app, tool_id, &tool.manifest.name).await?;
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
#[derive(Serialize, specta::Type)]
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
        tool_id: NetworkId,
    },
}

/// Gets the tool a link or a tool file points to, and checks it: its rules
/// must compile, and if its files name an author, that
/// author must have published exactly this version. Files are those the
/// system opened with the app or that were dropped on it.
#[tauri::command]
#[specta::specta]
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
    let checked = match tools.check(bundle).await? {
        Ok(checked) => checked,
        Err(tool_id) => return Ok(Checked::AlreadyInstalled { tool_id }),
    };
    let tool = checked.tool();
    let name = tool.manifest.name.clone();
    let icon = tool.files()[&tool.manifest.icon].clone();
    let icon_type = image_type(&tool.manifest.icon);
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
#[specta::specta]
pub async fn install(
    tools: State<'_, Tools>,
    pending: State<'_, PendingInstalls>,
    pending_id: String,
) -> Result<NetworkId, CommandError> {
    let tool = pending
        .take(&pending_id)
        .ok_or("that install is no longer pending")?;
    Ok(tools.install(tool).await?)
}

#[tauri::command]
#[specta::specta]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

/// Makes sure the relay holds the tool and gives the link that installs
/// it, for a week.
#[tauri::command]
#[specta::specta]
pub async fn share_tool(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<String, CommandError> {
    let hash = tools.share(tool_id).await?;
    Ok(links::share_link(&hash))
}

/// Writes an installed tool as a `.tool` file at `path`, for someone to open
/// with the app. Nothing leaves the device but the file.
#[tauri::command]
#[specta::specta]
pub async fn save_tool_file(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
    path: std::path::PathBuf,
) -> Result<(), CommandError> {
    std::fs::write(path, tools.zip(tool_id).await?)?;
    Ok(())
}

/// Clones the tool as a new tool of this device's, called `name`; gives the
/// clone's id.
#[tauri::command]
#[specta::specta]
pub async fn clone_tool(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
    name: String,
) -> Result<NetworkId, CommandError> {
    Ok(tools.clone_tool(tool_id, &name).await?)
}

/// The tool files the system opened with the app since the last call.
#[tauri::command]
#[specta::specta]
pub fn take_opened_files(opened: State<'_, OpenedFiles>) -> Vec<String> {
    opened.take().into_iter().map(String::from).collect()
}

/// Every tool's change requests as this device is concerned with them: for
/// the author those waiting for an answer, for anyone else their newest. Now
/// and each time they or the tools change.
#[subscription]
pub async fn subscribe_to_change_requests(
    tools: State<'_, Tools>,
) -> Result<
    impl Stream<Item = Result<HashMap<NetworkId, ToolChangeRequests>, String>> + use<>,
    CommandError,
> {
    Ok(tools
        .watch_change_requests()
        .map(|requests| requests.map_err(|error| error.to_string())))
}

/// Opens every tool's network for a moment, so that change requests and
/// their answers come in. Resolves once done.
#[tauri::command]
#[specta::specta]
pub async fn catch_up_on_change_requests(tools: State<'_, Tools>) -> Result<(), CommandError> {
    tools.catch_up().await;
    Ok(())
}

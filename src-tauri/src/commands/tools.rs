use serde::Serialize;
use tauri::{AppHandle, State};
use tool::NetworkId;

use super::{CommandError, changing_tools};

use crate::{
    changed::Mutated,
    links, opened_files,
    pending_installs::PendingInstalls,
    sharing::Sharing,
    tools::{CheckedTool, ToolChangeRequests, ToolInfo, Tools, VersionInfo},
};

#[tauri::command]
#[specta::specta]
pub async fn tool(tools: State<'_, Tools>, tool_id: NetworkId) -> Result<ToolInfo, CommandError> {
    Ok(tools.tool_info(tool_id).await?)
}

/// The tool's versions, newest first, as its network last said.
#[tauri::command]
#[specta::specta]
pub fn tool_versions(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<Vec<VersionInfo>, CommandError> {
    Ok(tools.tool_versions(tool_id)?)
}

/// The tool's change requests as this device is concerned with them: for
/// the author those waiting for an answer, for anyone else their newest.
#[tauri::command]
#[specta::specta]
pub async fn tool_change_requests(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<ToolChangeRequests, CommandError> {
    Ok(tools.tool_change_requests(tool_id).await?)
}

/// Removes the tool from this device, with its data, closing its window
/// first where it has one.
#[tauri::command]
#[specta::specta]
pub async fn delete_tool(
    app: AppHandle,
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<Mutated<()>, CommandError> {
    #[cfg(desktop)]
    crate::tool_windows::close(&app, tool_id);
    #[cfg(mobile)]
    let _ = app;
    changing_tools(&tools, tools.uninstall(tool_id)).await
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
    route: Option<String>,
) -> Result<bool, CommandError> {
    #[cfg(desktop)]
    {
        let title = tools.name(tool_id)?;
        crate::tool_windows::show(&app, tool_id, &title, route.as_deref()).await?;
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, tools, tool_id, route);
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
        /// What its author calls it. Nobody's yet, it is called whatever the
        /// person says as they install it: this is what its file is called,
        /// or nothing where the system doesn't say.
        name: String,
        is_nobodys: bool,
        icon: Vec<u8>,
        /// Where in the tool the link points, to show it there.
        route: Option<String>,
    },
    AlreadyInstalled {
        tool_id: NetworkId,
        route: Option<String>,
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
    let mut file_name = String::new();
    let (bundle, route) = match opened_files::tool_file_at(&url) {
        Some(file) => {
            file_name = opened_files::name_of(&file).unwrap_or_default();
            (opened_files::read(&app, file)?, None)
        }
        None => {
            let link = links::link_in(&url)?;
            (sharing.fetch(link.bundle).await?, link.route)
        }
    };
    let checked = match tools.check(bundle).await? {
        Ok(checked) => checked,
        Err(tool_id) => return Ok(Checked::AlreadyInstalled { tool_id, route }),
    };
    let icon = checked.tool().ui().icon().as_str().into();
    let (name, is_nobodys) = match &checked {
        CheckedTool::MadeHere(_) => (file_name, true),
        CheckedTool::Published { name, .. } => (name.clone(), false),
    };
    Ok(Checked::Pending {
        pending_id: pending.keep(checked),
        name,
        is_nobodys,
        icon,
        route,
    })
}

/// Installs a tool that was checked, called `name` if it was nobody's.
#[tauri::command]
#[specta::specta]
pub async fn install(
    tools: State<'_, Tools>,
    pending: State<'_, PendingInstalls>,
    pending_id: String,
    name: Option<String>,
) -> Result<Mutated<NetworkId>, CommandError> {
    let tool = pending
        .take(&pending_id)
        .ok_or("that install is no longer pending")?;
    changing_tools(&tools, tools.install(tool, name.as_deref())).await
}

#[tauri::command]
#[specta::specta]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

/// Makes sure the relay holds the tool and gives its link, which opens it
/// at `route` inside it if given: in the app where it is installed, and
/// to look at on the web where it is not.
#[tauri::command]
#[specta::specta]
pub async fn share_tool(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
    route: Option<String>,
) -> Result<String, CommandError> {
    let hash = tools.share(tool_id).await?;
    Ok(links::share_link(&hash, route.as_deref()))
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

/// Goes back to the tool as its author has it, and lets go of what this
/// person made theirs of it.
#[tauri::command]
#[specta::specta]
pub async fn use_official(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<Mutated<()>, CommandError> {
    changing_tools(&tools, tools.use_official(tool_id)).await
}

/// Clones the tool as a new tool of this device's, called `name`; gives the
/// clone's id.
#[tauri::command]
#[specta::specta]
pub async fn clone_tool(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
    name: String,
) -> Result<Mutated<NetworkId>, CommandError> {
    changing_tools(&tools, tools.clone_tool(tool_id, &name)).await
}

/// Opens every tool's network for a moment, so that change requests and
/// their answers come in, told as they do. Resolves once done.
#[tauri::command]
#[specta::specta]
pub async fn catch_up_on_change_requests(tools: State<'_, Tools>) -> Result<(), CommandError> {
    tools.catch_up().await;
    Ok(())
}

use serde::Serialize;
use tauri::{AppHandle, State};
use tool::{NetworkId, ToolBundle};

use super::{CommandError, run_and_report_changed_tools};

use crate::{
    changed::WithWhatChanged,
    cloning::clone_tool as clone_as,
    links, opened_files,
    pending_installs::{PendingInstall, PendingInstalls},
};
use tools_runtime::{ChangeRequestInfo, PublishedCheck, ToolInfo, ToolsRuntime, VersionInfo};

#[tauri::command]
#[specta::specta]
pub async fn tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
) -> Result<ToolInfo, CommandError> {
    Ok(tools.tool_info(tool_id).await?)
}

/// The tool's versions, newest first, as its network last said.
#[tauri::command]
#[specta::specta]
pub fn tool_versions(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
) -> Result<Vec<VersionInfo>, CommandError> {
    Ok(tools.tool_versions(tool_id)?)
}

/// The change requests that wait for the person to answer them, newest first:
/// none for a tool of someone else's.
#[tauri::command]
#[specta::specta]
pub async fn change_requests_to_answer(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
) -> Result<Vec<ChangeRequestInfo>, CommandError> {
    Ok(tools.change_requests_to_answer(tool_id).await?)
}

/// The newest change the person asked the tool's author for, if any.
#[tauri::command]
#[specta::specta]
pub async fn my_newest_change_request(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
) -> Result<Option<ChangeRequestInfo>, CommandError> {
    Ok(tools.my_newest_change_request(tool_id).await?)
}

/// Removes the tool from this device, with its data, closing its window
/// first where it has one.
#[tauri::command]
#[specta::specta]
pub async fn delete_tool(
    app: AppHandle,
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
) -> Result<WithWhatChanged<()>, CommandError> {
    #[cfg(desktop)]
    crate::tool_windows::close(&app, tool_id);
    #[cfg(mobile)]
    let _ = app;
    run_and_report_changed_tools(&tools, tools.uninstall(tool_id)).await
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
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
    route: Option<String>,
) -> Result<bool, CommandError> {
    #[cfg(desktop)]
    {
        let tool = tools.get(tool_id).await?;
        crate::tool_windows::show(&app, tool_id, tool.name(), route.as_deref()).await?;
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
pub enum ToolToInstallCheck {
    Pending {
        pending_id: String,
        name: String,
        icon: Vec<u8>,
        /// Where in the tool the link points, to show it there.
        route: Option<String>,
    },
    AlreadyInstalled {
        tool_id: NetworkId,
        route: Option<String>,
    },
}

/// Gets the tool a link points to, and checks it as `checked` does.
#[tauri::command]
#[specta::specta]
pub async fn check_tool_link(
    tools: State<'_, ToolsRuntime>,
    pending: State<'_, PendingInstalls>,
    link: String,
) -> Result<ToolToInstallCheck, CommandError> {
    let link = links::parse_tool_link(&link)?;
    let bundle = tools.fetch_shared_bundle(link.bundle).await?;
    check_and_wait_for_agreement(&tools, &pending, bundle, link.route).await
}

/// Reads a tool file, by its URL or its path, and checks it as `checked`
/// does. Files are those the system opened with the app or that were dropped
/// on it.
#[tauri::command]
#[specta::specta]
pub async fn check_tool_file(
    app: AppHandle,
    tools: State<'_, ToolsRuntime>,
    pending: State<'_, PendingInstalls>,
    file: String,
) -> Result<ToolToInstallCheck, CommandError> {
    let bundle = opened_files::read(&app, &file)?;
    check_and_wait_for_agreement(&tools, &pending, bundle, None).await
}

/// Checks a tool: its rules must compile, and if its files name an author,
/// that author must have published exactly this version. Files that name none
/// are a new tool of this device's, once the person agrees.
async fn check_and_wait_for_agreement(
    tools: &ToolsRuntime,
    pending: &PendingInstalls,
    bundle: ToolBundle,
    route: Option<String>,
) -> Result<ToolToInstallCheck, CommandError> {
    let install = if bundle.has_genesis() {
        match tools.check_published(bundle).await? {
            PublishedCheck::Published(published) => PendingInstall::Published(published),
            PublishedCheck::AlreadyInstalled(tool_id) => {
                return Ok(ToolToInstallCheck::AlreadyInstalled { tool_id, route });
            }
        }
    } else {
        let first_version = tools.add_genesis_by_this_device(bundle)?;
        PendingInstall::NewTool(tools.check_new_tool(first_version).await?)
    };
    let tool = install.tool();
    let name = tool.name().to_string();
    let icon = tool.icon().as_str().into();
    Ok(ToolToInstallCheck::Pending {
        pending_id: pending.keep(install),
        name,
        icon,
        route,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn install(
    tools: State<'_, ToolsRuntime>,
    pending: State<'_, PendingInstalls>,
    pending_id: String,
) -> Result<WithWhatChanged<NetworkId>, CommandError> {
    let install = pending
        .take(&pending_id)
        .ok_or("that install is no longer pending")?;
    let installing = async {
        match install {
            PendingInstall::NewTool(tool) => tools.create_tool(tool.bundle().clone()).await,
            PendingInstall::Published(published) => tools.install_published(published).await,
        }
    };
    run_and_report_changed_tools(&tools, installing).await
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
    tools: State<'_, ToolsRuntime>,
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
    tools: State<'_, ToolsRuntime>,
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
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
    name: String,
) -> Result<WithWhatChanged<NetworkId>, CommandError> {
    run_and_report_changed_tools(&tools, clone_as(&tools, tool_id, &name)).await
}

/// Opens every tool's network for a moment, so that change requests and
/// their answers come in, told as they do. Resolves once done.
#[tauri::command]
#[specta::specta]
pub async fn catch_up_on_change_requests(
    tools: State<'_, ToolsRuntime>,
) -> Result<(), CommandError> {
    tools.catch_up().await;
    Ok(())
}

use serde::Serialize;
use tauri::{AppHandle, State};
use tool::{OpHash, Site, ToolBundle, ToolId};

use super::{CommandError, run_and_report_changed_tools};

use crate::{
    changed::WithWhatChanged, cloning::clone_tool as clone_as, links,
    notifications::change_requests::Language, opened_tool_files, pending_installs::PendingInstalls,
};
use tools_runtime::{
    ChangeRequestInfo, CustomizationState, MyChangeRequest, Permission, PublishedCheck, ToolInfo,
    ToolsRuntime, ToolsRuntimeError,
};

#[tauri::command]
#[specta::specta]
pub async fn tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<ToolInfo, CommandError> {
    Ok(tools.tool_info(tool_id).await?)
}

/// Empty for someone else's tool.
#[tauri::command]
#[specta::specta]
pub async fn change_requests_to_answer(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<Vec<ChangeRequestInfo>, CommandError> {
    Ok(tools.change_requests_to_answer(tool_id).await?)
}

#[tauri::command]
#[specta::specta]
/// Newest first.
pub async fn my_change_requests(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<Vec<MyChangeRequest>, CommandError> {
    Ok(tools.my_change_requests(tool_id).await?)
}

#[tauri::command]
#[specta::specta]
pub async fn mark_change_request_answers_seen(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    change_requests: Vec<OpHash>,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(
        &tools,
        Box::pin(tools.mark_change_request_answers_seen(tool_id, change_requests)),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn dismiss_change_request(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    change_request: OpHash,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(
        &tools,
        Box::pin(tools.dismiss_change_request(tool_id, change_request)),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn withdraw_change_request(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    change_request: OpHash,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(
        &tools,
        Box::pin(tools.withdraw_change_request(tool_id, change_request)),
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_tool(
    app: AppHandle,
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<WithWhatChanged<()>, CommandError> {
    #[cfg(desktop)]
    crate::tool_windows::close(&app, tool_id);
    #[cfg(mobile)]
    let _ = app;
    run_and_report_changed_tools(&tools, Box::pin(tools.uninstall(tool_id))).await
}

// A phone has no tool windows, but the bindings must read the same everywhere.
#[cfg_attr(mobile, allow(dead_code))]
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
pub struct ToolClosed(pub ToolId);

/// False on a phone, which shows the tool in the one window it has.
#[tauri::command]
#[specta::specta]
pub async fn show_tool_window(
    app: AppHandle,
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    route: Option<String>,
) -> Result<bool, CommandError> {
    #[cfg(desktop)]
    {
        let tool = tools.compiled_tool(tool_id).await?;
        crate::tool_windows::show(&app, tool_id, tool.name(), route.as_deref()).await?;
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, tools, tool_id, route);
        Ok(false)
    }
}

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
        /// Installing it lets it read from them.
        sites: Vec<Site>,
        /// A new tool of the person's own, not one they join.
        starts_empty: bool,
        route: Option<String>,
    },
    AlreadyInstalled {
        tool_id: ToolId,
        route: Option<String>,
    },
}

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

/// `file` is a URL the system opened the app with, or the path of a file dropped on it.
#[tauri::command]
#[specta::specta]
pub async fn check_tool_file(
    app: AppHandle,
    tools: State<'_, ToolsRuntime>,
    pending: State<'_, PendingInstalls>,
    file: String,
) -> Result<ToolToInstallCheck, CommandError> {
    let bundle = opened_tool_files::read(&app, &file)?;
    check_and_wait_for_agreement(&tools, &pending, bundle, None).await
}

/// With a genesis, its author must have published exactly this version; without one it is a
/// new tool of this device's.
async fn check_and_wait_for_agreement(
    tools: &ToolsRuntime,
    pending: &PendingInstalls,
    bundle: ToolBundle,
    route: Option<String>,
) -> Result<ToolToInstallCheck, CommandError> {
    let starts_empty = !bundle.has_genesis();
    let checked = if !starts_empty {
        match tools.check_published(bundle).await? {
            PublishedCheck::Published(published) => published,
            PublishedCheck::AlreadyInstalled(tool_id) => {
                return Ok(ToolToInstallCheck::AlreadyInstalled { tool_id, route });
            }
        }
    } else {
        let first_version = tools.add_genesis_by_this_device(bundle)?;
        tools.check_new_tool(first_version).await?
    };
    let tool = checked.tool();
    let name = tool.name().to_string();
    let icon = tool.icon().as_str().into();
    let sites = tool.manifest().sites.clone();
    Ok(ToolToInstallCheck::Pending {
        pending_id: pending.add(checked),
        name,
        icon,
        sites,
        starts_empty,
        route,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn install(
    tools: State<'_, ToolsRuntime>,
    pending: State<'_, PendingInstalls>,
    pending_id: String,
) -> Result<WithWhatChanged<ToolId>, CommandError> {
    let checked = pending
        .take(&pending_id)
        .ok_or("that install is no longer pending")?;
    let sites = checked.tool().manifest().sites.clone();
    let installing = async {
        let tool_id = tools.install(checked).await?;
        if !sites.is_empty() {
            let letting = tools.set_sites_permission(tool_id, sites, Permission::Granted);
            // It is installed all the same, and asks when it needs them.
            if let Err(error) = letting.await {
                log::error!("could not keep the sites {tool_id} may read from: {error}");
            }
        }
        Ok::<_, ToolsRuntimeError>(tool_id)
    };
    run_and_report_changed_tools(&tools, Box::pin(installing)).await
}

#[tauri::command]
#[specta::specta]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

#[tauri::command]
#[specta::specta]
pub async fn share_tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    route: Option<String>,
    language: Language,
) -> Result<String, CommandError> {
    let hash = tools.upload_authors_version(tool_id).await?;
    Ok(links::share_link(&hash, route.as_deref(), language))
}

#[tauri::command]
#[specta::specta]
pub async fn share_tool_empty(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    language: Language,
) -> Result<String, CommandError> {
    let hash = tools.upload_without_owner(tool_id).await?;
    Ok(links::share_link(&hash, None, language))
}

#[tauri::command]
#[specta::specta]
pub async fn save_tool_file(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    path: std::path::PathBuf,
) -> Result<(), CommandError> {
    std::fs::write(path, tools.pack_as_tool_file(tool_id).await?)?;
    Ok(())
}

/// Back to the author's version, without the person's changes.
#[tauri::command]
#[specta::specta]
pub async fn remove_customization(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(&tools, Box::pin(tools.remove_customization(tool_id))).await
}

#[tauri::command]
#[specta::specta]
pub async fn clone_tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    name: String,
) -> Result<WithWhatChanged<ToolId>, CommandError> {
    run_and_report_changed_tools(&tools, Box::pin(clone_as(&tools, tool_id, &name))).await
}

#[tauri::command]
#[specta::specta]
pub async fn catch_up_on_change_requests(
    tools: State<'_, ToolsRuntime>,
) -> Result<(), CommandError> {
    tools.fetch_change_requests_of_all_tools().await;
    Ok(())
}

/// Another of the person's devices may have moved the tool on: what is told after
/// is whether it still diverges once brought along here.
#[tauri::command]
#[specta::specta]
pub async fn bring_customization_along(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<WithWhatChanged<Option<CustomizationState>>, CommandError> {
    run_and_report_changed_tools(&tools, Box::pin(tools.bring_customization_along(tool_id))).await
}

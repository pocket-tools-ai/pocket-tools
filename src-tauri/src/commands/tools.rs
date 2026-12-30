use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tool::{OpHash, ToolId};

use super::{CommandError, run_and_report_changed_tools};

use crate::{
    changed::WithWhatChanged, cloning::clone_tool as clone_as, links,
    notifications::change_requests::Language, opened_tool_files, pending_installs::PendingInstalls,
};
use tools_runtime::{
    ChangeRequestInfo, CheckedTool, CustomizationState, MyChangeRequest, OpenedInvite,
    PublishedCheck, ToolInfo, ToolsRuntime,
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
        /// A new tool of the person's own, not one they join.
        starts_empty: bool,
        route: Option<String>,
    },
    AlreadyInstalled {
        tool_id: ToolId,
        route: Option<String>,
    },
    /// The link was reset, or never was one.
    LinkLeadsNowhere,
}

#[tauri::command]
#[specta::specta]
pub async fn check_tool_link(
    tools: State<'_, ToolsRuntime>,
    pending: State<'_, PendingInstalls>,
    link: String,
) -> Result<ToolToInstallCheck, CommandError> {
    let link = links::parse_tool_link(&link)?;
    let route = link.route;
    Ok(match tools.open_invite(link.invite_code).await? {
        OpenedInvite::ToJoin(checked) => wait_for_agreement(&pending, checked, false, route),
        OpenedInvite::AlreadyInstalled(tool_id) => {
            ToolToInstallCheck::AlreadyInstalled { tool_id, route }
        }
        OpenedInvite::LeadsNowhere => ToolToInstallCheck::LinkLeadsNowhere,
    })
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
    // With a genesis, its author must have published exactly this version; without one it is a
    // new tool of this device's.
    if !bundle.has_genesis() {
        let first_version = tools.add_genesis_by_this_device(bundle)?;
        let checked = tools.check_new_tool(first_version).await?;
        return Ok(wait_for_agreement(&pending, checked, true, None));
    }
    Ok(match tools.check_published(bundle).await? {
        PublishedCheck::Published(checked) => wait_for_agreement(&pending, checked, false, None),
        PublishedCheck::AlreadyInstalled(tool_id) => ToolToInstallCheck::AlreadyInstalled {
            tool_id,
            route: None,
        },
    })
}

fn wait_for_agreement(
    pending: &PendingInstalls,
    checked: CheckedTool,
    starts_empty: bool,
    route: Option<String>,
) -> ToolToInstallCheck {
    let tool = checked.tool();
    let name = tool.name().to_string();
    let icon = tool.icon().as_str().into();
    ToolToInstallCheck::Pending {
        pending_id: pending.add(checked),
        name,
        icon,
        starts_empty,
        route,
    }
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
    run_and_report_changed_tools(&tools, Box::pin(tools.install(checked))).await
}

#[tauri::command]
#[specta::specta]
pub fn cancel_install(pending: State<'_, PendingInstalls>, pending_id: String) {
    pending.take(&pending_id);
}

/// `None` while its author has invited nobody, for someone else's tool that came in a file.
#[tauri::command]
#[specta::specta]
pub async fn invite_link(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    route: Option<String>,
    language: Language,
) -> Result<Option<String>, CommandError> {
    let code = tools.invite_code(tool_id).await?;
    Ok(code.map(|code| links::invite_link(&code, route.as_deref(), language)))
}

/// The new link, once the one before lets nobody else in.
#[tauri::command]
#[specta::specta]
pub async fn reset_invite_link(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    language: Language,
) -> Result<String, CommandError> {
    let code = tools.reset_invite_link(tool_id).await?;
    Ok(links::invite_link(&code, None, language))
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

/// Where it can be handed to another app from, which a phone has no other place for.
#[tauri::command]
#[specta::specta]
pub async fn tool_file_to_share(
    app: AppHandle,
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<String, CommandError> {
    let name = tools.compiled_tool(tool_id).await?.name().to_string();
    let contents = tools.pack_as_tool_file(tool_id).await?;
    let dir = app.path().app_cache_dir()?.join("tool-files-to-share");
    // Those shared before: whichever app took one has read it by now.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(tool_file_name(&name));
    std::fs::write(&file, contents)?;
    let url = tauri::Url::from_file_path(&file).map_err(|()| "the file has no address")?;
    Ok(url.into())
}

/// The tool's name, but for what a file's name can't have.
fn tool_file_name(tool_name: &str) -> String {
    let name: String = tool_name
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    format!("{}.tool", name.trim_matches(['.', ' ']))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tools_file_is_named_after_it() {
        assert_eq!(
            tool_file_name("Llista de la compra"),
            "Llista de la compra.tool"
        );
        assert_eq!(tool_file_name("../qui sap?"), "-qui sap-.tool");
    }
}

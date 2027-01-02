use base64::{Engine, prelude::BASE64_STANDARD};
use serde::Serialize;
use tauri::{AppHandle, State};
use tool::{Author, BlobHash, OpHash, PreferredLanguages, ToolId};

use super::{CommandError, run_and_report_changed_tools};

use crate::{
    changed::WithWhatChanged, cloning::clone_tool as clone_as, links,
    notifications::change_requests::Language, opened_tool_files, pending_installs::PendingInstalls,
};
use tools_runtime::{
    AuthorRequestInfo, ChangeRequestInfo, CheckedTool, MyChangeRequest, OpenedInvite,
    PublishedCheck, ToolAuthors, ToolInfo, ToolsRuntime,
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
pub async fn tool_authors(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<ToolAuthors, CommandError> {
    Ok(tools.tool_authors(tool_id).await?)
}

/// In base64. `None` if this device does not have it.
#[tauri::command]
#[specta::specta]
pub async fn author_avatar_jpeg(
    tools: State<'_, ToolsRuntime>,
    avatar: BlobHash,
) -> Result<Option<String>, CommandError> {
    let jpeg = tools.author_avatar_jpeg(avatar).await;
    Ok(jpeg.map(|jpeg| jpeg.to_string()))
}

/// Empty for someone else's tool.
#[tauri::command]
#[specta::specta]
pub fn author_requests(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<Vec<AuthorRequestInfo>, CommandError> {
    Ok(tools.author_requests(tool_id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn ask_to_be_author(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(&tools, Box::pin(tools.ask_to_be_author(tool_id))).await
}

#[tauri::command]
#[specta::specta]
pub async fn accept_author(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    request: OpHash,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(&tools, Box::pin(tools.accept_author(tool_id, request))).await
}

#[tauri::command]
#[specta::specta]
pub async fn decline_author(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    request: OpHash,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(&tools, Box::pin(tools.decline_author(tool_id, request))).await
}

/// Also the person, to stop being one.
#[tauri::command]
#[specta::specta]
pub async fn remove_author(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    author: Author,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(&tools, Box::pin(tools.remove_author(tool_id, author))).await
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
        crate::tool_windows::show(
            &app,
            tool_id,
            tool.name_for(&tools.preferred_languages()),
            route.as_deref(),
        )
        .await?;
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, tools, tool_id, route);
        Ok(false)
    }
}

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AuthorToShow {
    name: String,
    /// In base64.
    avatar_jpeg: Option<String>,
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
        /// Its authors, as far as they have said who they are.
        authors: Vec<AuthorToShow>,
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
        OpenedInvite::ToJoin(checked) => wait_for_agreement(
            &pending,
            &tools.preferred_languages(),
            checked,
            false,
            route,
        ),
        OpenedInvite::AlreadyInstalled(tool_id) => {
            ToolToInstallCheck::AlreadyInstalled { tool_id, route }
        }
        OpenedInvite::LeadsNowhere => ToolToInstallCheck::LinkLeadsNowhere,
    })
}

/// So that what is pasted into the launcher and is none is left alone.
#[tauri::command]
#[specta::specta]
pub fn tool_link_in_text(text: String) -> Option<String> {
    links::tool_link_in_text(&text)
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
        return Ok(wait_for_agreement(
            &pending,
            &tools.preferred_languages(),
            checked,
            true,
            None,
        ));
    }
    Ok(match tools.check_published(bundle).await? {
        PublishedCheck::Published(checked) => {
            wait_for_agreement(&pending, &tools.preferred_languages(), checked, false, None)
        }
        PublishedCheck::AlreadyInstalled(tool_id) => ToolToInstallCheck::AlreadyInstalled {
            tool_id,
            route: None,
        },
    })
}

fn wait_for_agreement(
    pending: &PendingInstalls,
    preferred: &PreferredLanguages,
    checked: CheckedTool,
    starts_empty: bool,
    route: Option<String>,
) -> ToolToInstallCheck {
    let tool = checked.tool();
    let name = tool.name_for(preferred).to_string();
    let icon = tool.icon().as_str().into();
    let authors = checked.published_by().iter().map(|author| AuthorToShow {
        name: author.name.clone(),
        avatar_jpeg: author
            .avatar_jpeg
            .as_ref()
            .map(|jpeg| BASE64_STANDARD.encode(jpeg)),
    });
    let authors = authors.collect();
    ToolToInstallCheck::Pending {
        pending_id: pending.add(checked),
        name,
        icon,
        starts_empty,
        authors,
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

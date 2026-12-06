use tauri::State;

use super::CommandError;

use crate::{
    app_node::{AppNode, PersonalOp},
    editing::{self, EditingSessions},
    filesystem::FileSystem,
    loaded_tools::LoadedTools,
    mailbox_url,
    open_tools::OpenTools,
    sharing,
    tools::{self, InstalledTool, ToolDraft},
};

#[tauri::command]
pub async fn create_tool(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    node: State<'_, AppNode>,
    draft: ToolDraft,
) -> Result<InstalledTool, CommandError> {
    let created = tools::create_from_template(&files, &draft)?;
    node.record_installed(&created.id, loaded.get(&created.id)?.as_ref())
        .await?;
    let first_draft = editing::first_draft_request(&draft);
    // A tool whose first draft failed is still the working template, so the
    // person lands in the obrador and can ask again.
    if let Err(error) =
        editing::change_tool(&files, &loaded, &sessions, &created.id, &first_draft).await
    {
        eprintln!(
            "The first draft of {} failed: {}",
            created.name,
            error.message()
        );
    } else {
        node.record_installed(&created.id, loaded.get(&created.id)?.as_ref())
            .await?;
    }
    Ok(created)
}

#[tauri::command]
pub async fn delete_tool(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    open_tools: State<'_, OpenTools>,
    node: State<'_, AppNode>,
    tool_id: String,
) -> Result<(), CommandError> {
    sessions.end(&tool_id);
    open_tools.close(&tool_id).await;
    let installed = node.personal().borrow().tools.clone();
    node.publish(PersonalOp::ToolRemoved {
        tool_id: tool_id.clone(),
    })
    .await?;
    Ok(tools::uninstall(&files, &loaded, &installed, &tool_id)?)
}

/// Leaves the tool's bundle on the mailbox and resolves with a link to it.
#[tauri::command]
pub async fn share_tool(
    loaded: State<'_, LoadedTools>,
    tool_id: String,
) -> Result<String, CommandError> {
    let url = mailbox_url().ok_or("there is no mailbox to share through")?;
    let zip = loaded
        .get(&tool_id)
        .and_then(|tool| Ok(tool.bundle().to_zip()?))?;
    let bundle_hash = sharing::upload(&url, zip).await?;
    Ok(sharing::link(&bundle_hash))
}

/// Fetches the tool a link points to and installs it.
#[tauri::command]
pub async fn open_link(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    node: State<'_, AppNode>,
    link: String,
) -> Result<InstalledTool, CommandError> {
    let url = mailbox_url().ok_or("there is no mailbox to fetch from")?;
    let bundle_hash = sharing::bundle_hash_in(&link)?;
    let bundle = sharing::download(&url, &bundle_hash).await?;
    let installed = node.personal().borrow().tools.clone();
    let tool = tools::install_zip(&files, &installed, &bundle)?;
    node.record_installed(&tool.id, loaded.get(&tool.id)?.as_ref())
        .await?;
    Ok(tool)
}

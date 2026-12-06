use tauri::State;

use super::CommandError;

use crate::{
    app_node::AppNode,
    editing::{self, EditingSessions},
    filesystem::FileSystem,
    loaded_tools::LoadedTools,
};

/// Resolves with what the agent says it changed.
#[tauri::command]
pub async fn request_change(
    files: State<'_, FileSystem>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    node: State<'_, AppNode>,
    tool_id: String,
    request: String,
) -> Result<String, CommandError> {
    let said = editing::change_tool(&files, &loaded, &sessions, &tool_id, &request).await?;
    // Its files changed, so it is no longer the same bundle.
    node.record_installed(&tool_id, loaded.get(&tool_id)?.as_ref())
        .await?;
    Ok(said)
}

#[tauri::command]
pub fn end_editing_session(sessions: State<'_, EditingSessions>, tool_id: String) {
    sessions.end(&tool_id);
}

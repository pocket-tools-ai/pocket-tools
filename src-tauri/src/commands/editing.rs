use tauri::State;

use crate::{
    Engines,
    editing::{self, EditingSessions},
    filesystem::FileSystem,
    tools::LoadedTools,
};

/// Resolves with what the agent says it changed.
#[tauri::command]
pub async fn request_change(
    files: State<'_, FileSystem>,
    engines: State<'_, Engines>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    tool_id: String,
    request: String,
) -> Result<String, String> {
    editing::change_tool(&files, &engines, &loaded, &sessions, &tool_id, &request).await
}

#[tauri::command]
pub fn end_editing_session(sessions: State<'_, EditingSessions>, tool_id: String) {
    sessions.end(&tool_id);
}

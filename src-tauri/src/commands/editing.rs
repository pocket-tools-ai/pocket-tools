use std::sync::Arc;

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tauri::State;

use super::CommandError;

use crate::{
    editing::{self, EditingSessions},
    filesystem::FileSystem,
    tools::LoadedTools,
};

/// Resolves with what the agent says it changed.
#[tauri::command]
pub async fn request_change(
    files: State<'_, FileSystem>,
    schema_validator: State<'_, Arc<JsonSchemaValidator>>,
    sandbox: State<'_, Arc<QuickJsSandbox>>,
    loaded: State<'_, LoadedTools>,
    sessions: State<'_, EditingSessions>,
    tool_id: String,
    request: String,
) -> Result<String, CommandError> {
    Ok(editing::change_tool(
        &files,
        &schema_validator,
        &sandbox,
        &loaded,
        &sessions,
        &tool_id,
        &request,
    )
    .await?)
}

#[tauri::command]
pub fn end_editing_session(sessions: State<'_, EditingSessions>, tool_id: String) {
    sessions.end(&tool_id);
}

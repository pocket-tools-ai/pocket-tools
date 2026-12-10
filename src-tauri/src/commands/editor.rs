//! What the tool editor's screen asks for. The voice model's two calls end
//! up here: `request_change` and `ask_question`.

use serde_json::Value;
use tauri::State;

use super::CommandError;
use crate::{
    editors::{ChangeTold, Editors},
    tools::{EditOutcome, Tools},
};

/// Starts editing the tool, on a draft of the version this device runs.
#[tauri::command]
pub async fn open_editor(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<(), CommandError> {
    Ok(editors.open(&tools, &tool_id).await?)
}

/// Has the coding agent change the draft as asked. Resolves once the change
/// passes every check, with what to tell the person; fails with `stopped`
/// if `stop_request` cut it short, and the draft is then as it was.
#[tauri::command]
pub async fn request_change(
    editors: State<'_, Editors>,
    tool_id: String,
    request: String,
) -> Result<ChangeTold, CommandError> {
    Ok(editors.request_change(&tool_id, &request).await?)
}

/// Has the coding agent answer a question about the tool, changing nothing.
#[tauri::command]
pub async fn ask_question(
    editors: State<'_, Editors>,
    tool_id: String,
    question: String,
) -> Result<String, CommandError> {
    Ok(editors.ask(&tool_id, &question).await?)
}

/// Stops the change or the question that runs for the tool.
#[tauri::command]
pub fn stop_request(editors: State<'_, Editors>, tool_id: String) {
    editors.stop(&tool_id);
}

/// The person is done: the draft becomes one edit of the tool. Resolves
/// with what became of it, or nothing if nothing was changed.
#[tauri::command]
pub async fn finish_editing(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<Option<EditOutcome>, CommandError> {
    Ok(editors.finish(&tools, &tool_id).await?)
}

/// Drops the draft.
#[tauri::command]
pub fn discard_editing(editors: State<'_, Editors>, tool_id: String) {
    editors.discard(&tool_id);
}

/// A session with the voice model, for the interface to talk to directly:
/// `{ provider, url, token, model }`, as the gateway hands it out.
#[tauri::command]
pub async fn voice_session(editors: State<'_, Editors>) -> Result<Value, CommandError> {
    Ok(editors.voice_session().await?)
}

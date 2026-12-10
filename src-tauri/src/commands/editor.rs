//! What the tool editor's screen asks for. The voice model's two calls end
//! up here, as `request_change` and `ask_question`, and so do the calls the
//! draft on show makes through the tool API.

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};
use tool_editor::{MockLog, MockMember};

use super::CommandError;
use crate::{
    editors::{ChangeTold, Editors, Finished},
    tools::Tools,
};

/// What the interface hears when a topic of an editor's stand-in backend
/// changed.
pub const DATA_CHANGED_EVENT: &str = "editor-data-changed";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DataChangedEvent<'a> {
    editor_id: &'a str,
    topic: &'a str,
}

pub fn emit_data_changed(app: &AppHandle, editor_id: &str, topic: &str) {
    let _ = app.emit(DATA_CHANGED_EVENT, DataChangedEvent { editor_id, topic });
}

/// Starts editing the tool, on a draft of the version this device runs and
/// a copy of its data. Resolves with the editor's id.
#[tauri::command]
pub async fn open_editor(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    tool_id: String,
) -> Result<String, CommandError> {
    Ok(editors.open(&tools, &tool_id).await?)
}

/// Starts editing a blank tool called `name`, which becomes a tool when the
/// person is done. Resolves with the editor's id.
#[tauri::command]
pub async fn create_in_editor(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    name: String,
) -> Result<String, CommandError> {
    Ok(editors.create(&tools, &name).await?)
}

/// Has the coding agent change the draft as asked. Resolves once the change
/// passes every check, with what to tell the person; fails with `stopped`
/// if `stop_request` cut it short, and the draft is then as it was.
#[tauri::command]
pub async fn request_change(
    editors: State<'_, Editors>,
    editor_id: String,
    request: String,
) -> Result<ChangeTold, CommandError> {
    Ok(editors.request_change(&editor_id, &request).await?)
}

/// Has the coding agent answer a question about the tool, changing nothing.
#[tauri::command]
pub async fn ask_question(
    editors: State<'_, Editors>,
    editor_id: String,
    question: String,
) -> Result<String, CommandError> {
    Ok(editors.ask(&editor_id, &question).await?)
}

/// Stops the change or the question that runs in the editor.
#[tauri::command]
pub fn stop_request(editors: State<'_, Editors>, editor_id: String) {
    editors.stop(&editor_id);
}

/// The person is done: the draft becomes one edit of the tool, or a new
/// tool. Resolves with what became of it, or nothing if nothing was changed.
#[tauri::command]
pub async fn finish_editing(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
) -> Result<Option<Finished>, CommandError> {
    Ok(editors.finish(&tools, &editor_id).await?)
}

/// Drops the draft and the copy of the data it ran on.
#[tauri::command]
pub fn discard_editing(editors: State<'_, Editors>, editor_id: String) {
    editors.discard(&editor_id);
}

/// A call the draft on show makes through the tool API, answered by the
/// editor's stand-in backend.
#[tauri::command]
pub async fn editor_call(
    editors: State<'_, Editors>,
    editor_id: String,
    method: String,
    args: Vec<Value>,
) -> Result<Value, CommandError> {
    Ok(editors.call(&editor_id, &method, &args)?)
}

#[tauri::command]
pub async fn editor_logs(
    editors: State<'_, Editors>,
    editor_id: String,
    topic: String,
) -> Result<Vec<MockLog>, CommandError> {
    Ok(editors.logs(&editor_id, &topic)?)
}

#[tauri::command]
pub async fn editor_members(
    editors: State<'_, Editors>,
    editor_id: String,
    topic: String,
) -> Result<Vec<MockMember>, CommandError> {
    Ok(editors.members(&editor_id, &topic)?)
}

/// A session with the voice model, for the interface to talk to directly:
/// `{ provider, url, token, model }`, as the agent gateway hands it out.
#[tauri::command]
pub async fn voice_session(editors: State<'_, Editors>) -> Result<Value, CommandError> {
    Ok(editors.voice_session().await?)
}

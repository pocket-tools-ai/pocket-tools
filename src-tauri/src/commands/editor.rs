//! What the tool editor's screen asks for. The voice model's two calls end
//! up here, as `request_change` and `ask_question`.

use tauri::State;
use tool::{NetworkId, OpHash};

use super::CommandError;
use crate::{
    editors::{Editors, Finished, Resolved},
    renders::PageShown,
    tools::Tools,
};

/// Starts editing the tool, on a draft of the version this device runs and
/// a copy of its data. Resolves with the editor's id.
#[tauri::command]
#[specta::specta]
pub async fn open_editor(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<String, CommandError> {
    Ok(editors.open(&tools, tool_id).await?)
}

/// Starts editing a blank tool called `name`, which becomes a tool when the
/// person is done. Resolves with the editor's id.
#[tauri::command]
#[specta::specta]
pub async fn create_in_editor(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    name: String,
) -> Result<String, CommandError> {
    Ok(editors.create(&tools, &name).await?)
}

/// Gives the draft another name, without asking the coding agent. Resolves
/// with the name as it was kept.
#[tauri::command]
#[specta::specta]
pub async fn rename_draft(
    editors: State<'_, Editors>,
    editor_id: String,
    name: String,
) -> Result<String, CommandError> {
    Ok(editors.rename(&editor_id, &name).await?)
}

/// Has the coding agent change the draft as asked. Resolves once the change
/// passes every check, with what to tell the person; fails with `stopped`
/// if `stop_request` cut it short, and the draft is then as it was.
#[tauri::command]
#[specta::specta]
pub async fn request_change(
    editors: State<'_, Editors>,
    editor_id: String,
    request: String,
) -> Result<tool_editor::Change, CommandError> {
    Ok(editors.request_change(&editor_id, &request).await?)
}

/// Has the coding agent answer a question about the tool, changing nothing.
#[tauri::command]
#[specta::specta]
pub async fn ask_question(
    editors: State<'_, Editors>,
    editor_id: String,
    question: String,
) -> Result<String, CommandError> {
    Ok(editors.ask(&editor_id, &question).await?)
}

/// Stops the change or the question that runs in the editor.
#[tauri::command]
#[specta::specta]
pub fn stop_request(editors: State<'_, Editors>, editor_id: String) {
    editors.stop(&editor_id);
}

/// The person is done: the draft becomes one edit of the tool, or a new
/// tool. Resolves with what became of it, or nothing if nothing was changed.
#[tauri::command]
#[specta::specta]
pub async fn finish_editing(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
) -> Result<Option<Finished>, CommandError> {
    Ok(editors.finish(&tools, &editor_id).await?)
}

/// Drops the draft and the copy of the data it ran on.
#[tauri::command]
#[specta::specta]
pub fn discard_editing(editors: State<'_, Editors>, editor_id: String) {
    editors.discard(&editor_id);
}

/// Starts trying a change request on the tool, as its author: a draft that is
/// the request brought onto the newest version, on a copy of the tool's
/// data. Resolves with the editor's id.
#[tauri::command]
#[specta::specta]
pub async fn open_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    tool_id: NetworkId,
    change_request: OpHash,
) -> Result<String, CommandError> {
    Ok(editors
        .open_change_request(&tools, tool_id, change_request)
        .await?)
}

/// Has the coding agent bring over what a change request and the newest
/// version both changed: the first change of an editor trying a request.
#[tauri::command]
#[specta::specta]
pub async fn resolve_conflicts(
    editors: State<'_, Editors>,
    editor_id: String,
) -> Result<Resolved, CommandError> {
    Ok(editors.resolve(&editor_id).await?)
}

/// Turns down the change request the editor tries, and closes the editor.
#[tauri::command]
#[specta::specta]
pub async fn decline_change_request(
    editors: State<'_, Editors>,
    tools: State<'_, Tools>,
    editor_id: String,
) -> Result<(), CommandError> {
    Ok(editors.decline(&tools, &editor_id).await?)
}

/// Has the coding agent tell the author what the change request the editor
/// tries does, from its files. Changes nothing.
#[tauri::command]
#[specta::specta]
pub async fn describe_change_request(
    editors: State<'_, Editors>,
    editor_id: String,
) -> Result<String, CommandError> {
    Ok(editors.describe(&editor_id).await?)
}

/// What the interface found when it rendered a draft for the coding
/// agent's check, as `request` asked.
#[tauri::command]
#[specta::specta]
pub fn draft_rendered(editors: State<'_, Editors>, request: u64, page: PageShown) {
    editors.render_answered(request, page);
}

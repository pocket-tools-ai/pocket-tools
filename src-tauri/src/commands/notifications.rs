use tauri::State;

use crate::notifications::AskingWhere;

/// Answers `WhereInToolAsked` from the page of the tool on screen, with
/// where in the tool it is.
#[tauri::command]
#[specta::specta]
pub fn here_in_tool(asking: State<'_, AskingWhere>, asked: u32, route: String) {
    asking.0.answer(asked, route);
}

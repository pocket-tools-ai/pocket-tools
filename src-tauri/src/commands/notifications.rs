use tauri::State;

use crate::notifications::AskingWhere;

/// Answers `WhereInToolAsked`: the route of the tool on screen, none for a
/// page of anything else.
#[tauri::command]
#[specta::specta]
pub fn here_in_tool(asking: State<'_, AskingWhere>, asked: u32, route: Option<String>) {
    asking.answer(asked, route);
}

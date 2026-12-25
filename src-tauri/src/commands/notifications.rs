use tauri::State;

use crate::notifications::RouteOnScreenRequests;

/// Answers `RouteOnScreenRequested` from the page of the tool on screen, with
/// where in the tool it is.
#[tauri::command]
#[specta::specta]
pub fn answer_route_on_screen(
    requests: State<'_, RouteOnScreenRequests>,
    request_id: u32,
    route: String,
) {
    requests.answer(request_id, route);
}

use tauri::State;

use crate::notifications::RouteOnScreenRequests;

#[tauri::command]
#[specta::specta]
pub fn answer_route_on_screen(
    requests: State<'_, RouteOnScreenRequests>,
    request_id: u32,
    route: String,
) {
    requests.answer(request_id, route);
}

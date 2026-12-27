use tauri::State;

use crate::notifications::{
    RouteOnScreenRequests,
    change_requests::{Language, NotificationLanguage},
};

/// The page's, so what the app says in a notification is in the language it shows.
#[tauri::command]
#[specta::specta]
pub fn use_notification_language(
    notification_language: State<'_, NotificationLanguage>,
    language: Language,
) {
    notification_language.set(language);
}

#[tauri::command]
#[specta::specta]
pub fn answer_route_on_screen(
    requests: State<'_, RouteOnScreenRequests>,
    request_id: u32,
    route: String,
) {
    requests.answer(request_id, route);
}

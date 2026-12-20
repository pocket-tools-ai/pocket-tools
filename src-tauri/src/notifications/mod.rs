//! What a tool's `notify.js` makes of an operation someone else wrote, shown
//! by the system, unless the person is looking at the very place in the tool
//! it would open: elsewhere in the tool, it still shows. Tapping one
//! opens the tool at the route it names, where the system tells the
//! interface of the tap: on a phone.

mod asking_where;
mod notified_operations;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::{NotificationExt, PermissionState};
use tool::{NetworkId, Notification};

use crate::{links, tools::Tools};

pub use asking_where::{AskingWhere, WhereInToolAsked};
pub use notified_operations::NotifiedOperations;

pub async fn show(app: &AppHandle, tool_id: NetworkId, notification: Notification) {
    if on_screen(app, tool_id, notification.route.as_deref()).await {
        return;
    }
    let notifications = app.notification();
    // Asked the first time there is something to show.
    let allowed = match notifications.permission_state() {
        Ok(PermissionState::Granted) => true,
        Ok(PermissionState::Prompt | PermissionState::PromptWithRationale) => matches!(
            notifications.request_permission(),
            Ok(PermissionState::Granted)
        ),
        Ok(PermissionState::Denied) | Err(_) => false,
    };
    if !allowed {
        return;
    }
    let mut shown = notifications
        .builder()
        .title(&notification.title)
        .body(&notification.body)
        .extra("toolId", tool_id.to_string());
    if let Some(route) = &notification.route {
        shown = shown.extra("route", route);
    }
    if let Some(thread) = &notification.thread {
        shown = shown.group(thread);
    }
    if let Err(error) = shown.show() {
        log::warn!("A notification of {tool_id} could not be shown: {error}");
    }
}

/// The person has the tool open at `route`, none being its start, in a
/// window that has the focus; where the system can't tell focus, open is
/// enough.
async fn on_screen(app: &AppHandle, tool_id: NetworkId, route: Option<&str>) -> bool {
    if app.state::<Tools>().node(tool_id).await.is_err() {
        return false;
    }
    #[cfg(desktop)]
    let window = crate::tool_windows::window_of(app, tool_id);
    #[cfg(mobile)]
    let window = app.get_webview_window("main");
    let Some(window) = window.filter(|window| window.is_focused().unwrap_or(true)) else {
        return false;
    };
    let on_screen = app
        .state::<AskingWhere>()
        .route_on_screen(app, &window, tool_id)
        .await;
    on_screen
        .is_some_and(|on_screen| links::route_of(&on_screen) == route.and_then(links::route_of))
}

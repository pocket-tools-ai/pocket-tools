//! What a tool's notification makes of an operation someone else wrote, shown
//! by the system, unless the person is looking at the very place in the tool
//! it would open: elsewhere in the tool, it still shows. A phone also shows
//! them for pushes (`push`). Tapping one opens the tool at the route it
//! names (`opened.rs`).

mod notified_operations;
#[cfg(mobile)]
pub mod push;
mod route_on_screen;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::{NotificationExt, PermissionState};
use tool::{NetworkId, Notification, OpHash};

use crate::links;
use tools_runtime::ToolsRuntime;

pub use notified_operations::NotifiedOperations;
pub use route_on_screen::{RouteOnScreenRequested, RouteOnScreenRequests};

/// Shows what the tool's notification made of the operation `hash`, unless a
/// push's handler showed it already.
pub async fn show(app: &AppHandle, tool_id: NetworkId, hash: &OpHash, notification: Notification) {
    if !claim_notification(&app.state::<NotifiedOperations>(), hash).await
        || is_person_looking_at_route(app, tool_id, notification.route.as_deref()).await
    {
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
        .auto_cancel();
    for (key, value) in tap_target_extra(tool_id, &notification) {
        shown = shown.extra(key, value);
    }
    if let Some(thread) = &notification.thread {
        shown = shown.group(thread);
    }
    if let Err(error) = shown.show() {
        log::warn!("A notification of {tool_id} could not be shown: {error}");
    }
}

/// What a notification carries for its tap to open the tool where it says:
/// the same whoever shows it, the app or a push's handler.
pub fn tap_target_extra(
    tool_id: NetworkId,
    notification: &Notification,
) -> Vec<(&'static str, String)> {
    let mut extra = vec![("toolId", tool_id.to_string())];
    extra.extend(notification.route.clone().map(|route| ("route", route)));
    extra
}

/// Claims the notification of the operation `hash` for the caller, to show
/// it: false if it was claimed before. Shown anyway if the record can't tell.
pub async fn claim_notification(notified: &NotifiedOperations, hash: &OpHash) -> bool {
    notified.claim(hash).await.unwrap_or_else(|error| {
        log::warn!("Showing a notification not knowing if it was: {error}");
        true
    })
}

/// The person has the tool open at `route`, none being its start, in a
/// window that has the focus on a desktop; on a phone, whose windows never
/// say they have it, on a page the person can see, as the page says.
pub async fn is_person_looking_at_route(
    app: &AppHandle,
    tool_id: NetworkId,
    route: Option<&str>,
) -> bool {
    if app.state::<ToolsRuntime>().node(tool_id).await.is_err() {
        return false;
    }
    #[cfg(desktop)]
    let window = crate::tool_windows::window_of(app, tool_id)
        .filter(|window| window.is_focused().unwrap_or(true));
    #[cfg(mobile)]
    let window = app.get_webview_window("main");
    let Some(window) = window else {
        return false;
    };
    let on_screen = app
        .state::<RouteOnScreenRequests>()
        .route_on_screen(app, &window, tool_id)
        .await;
    on_screen.is_some_and(|on_screen| {
        links::normalize_route(&on_screen) == route.and_then(links::normalize_route)
    })
}

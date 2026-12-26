//! A notification is not shown when the person is looking at the very place in the tool it would
//! open; elsewhere in the tool, it still shows.

mod notified_operations;
#[cfg(mobile)]
pub mod push;
mod route_on_screen;

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::{NotificationExt, PermissionState};
use tool::{Notification, OpHash, ToolId};

use crate::links;
use tools_runtime::ToolsRuntime;

pub use notified_operations::NotifiedOperations;
pub use route_on_screen::{RouteOnScreenRequested, RouteOnScreenRequests};

pub async fn show(app: &AppHandle, tool_id: ToolId, hash: &OpHash, notification: Notification) {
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

pub fn tap_target_extra(
    tool_id: ToolId,
    notification: &Notification,
) -> Vec<(&'static str, String)> {
    let mut extra = vec![("toolId", tool_id.to_string())];
    extra.extend(notification.route.clone().map(|route| ("route", route)));
    extra
}

/// False if it was claimed before.
pub async fn claim_notification(notified: &NotifiedOperations, hash: &OpHash) -> bool {
    notified.claim(hash).await.unwrap_or_else(|error| {
        log::warn!("Showing a notification not knowing if it was: {error}");
        true
    })
}

/// Without a `route`, the tool's start. A phone's windows never say they have the focus: there
/// only a page the person can see answers.
pub async fn is_person_looking_at_route(
    app: &AppHandle,
    tool_id: ToolId,
    route: Option<&str>,
) -> bool {
    if app
        .state::<ToolsRuntime>()
        .node_of_open_tool(tool_id)
        .await
        .is_err()
    {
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

//! A notification is not shown when the person is looking at the very place in the tool it would
//! open; elsewhere in the tool, it still shows.

pub mod change_requests;
mod notified_operations;
#[cfg(mobile)]
pub mod push;
mod route_on_screen;
mod tool_icon;

use tauri::{AppHandle, Manager, Url};
use tauri_plugin_notification::{NotificationExt, PermissionState};
use tool::{Notification, OpHash, ToolId};

use crate::links;
use tools_runtime::ToolsRuntime;

pub use notified_operations::NotifiedOperations;
pub use route_on_screen::{RouteOnScreenRequested, RouteOnScreenRequests};
use tool_icon::tool_icon_as_base64_png;

pub async fn show(app: &AppHandle, tool_id: ToolId, hash: &OpHash, notification: Notification) {
    if !claim_notification(&app.state::<NotifiedOperations>(), hash).await
        || is_person_looking_at_route(app, tool_id, notification.route.as_deref()).await
    {
        return;
    }
    let route = app_route(tool_id, notification.route.as_deref());
    show_notification(
        app,
        tool_id,
        &notification.title,
        &notification.body,
        route,
        notification.thread.as_deref(),
    )
    .await;
}

/// `app_route` is what a tap on it opens.
async fn show_notification(
    app: &AppHandle,
    tool_id: ToolId,
    title: &str,
    body: &str,
    app_route: String,
    thread: Option<&str>,
) {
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
        .title(title)
        .body(body)
        .route(app_route)
        .auto_cancel();
    if let Some(thread) = thread {
        shown = shown.group(thread);
    }
    // The plugin shows it nowhere else.
    if cfg!(target_os = "android")
        && let Some(icon) = tool_icon_as_base64_png(&app.state::<ToolsRuntime>(), tool_id).await
    {
        shown = shown.large_icon_bytes(icon);
    }
    if let Err(error) = shown.show() {
        log::warn!("A notification could not be shown: {error}");
    }
}

/// A tool's page in the app, as `ui/src/routes.ts` names it, at a route inside the tool. On Android
/// the plugin loses a notification's `extra`, or fails on it, so a tap has only this to go by.
pub fn app_route(tool_id: ToolId, route_in_tool: Option<&str>) -> String {
    let mut page = Url::parse("app:/").expect("a URL");
    page.set_path(&format!("/tool/{tool_id}/"));
    if let Some(route) = route_in_tool {
        page.query_pairs_mut().append_pair("route", route);
    }
    match page.query() {
        Some(query) => format!("{}?{query}", page.path()),
        None => page.path().to_string(),
    }
}

pub fn parse_app_route(app_route: &str) -> Option<(ToolId, Option<String>)> {
    let page = Url::parse("app:/").ok()?.join(app_route).ok()?;
    let tool_id = page.path().strip_prefix("/tool/")?.strip_suffix('/')?;
    let route_in_tool = page
        .query_pairs()
        .find_map(|(key, value)| (key == "route").then(|| value.into_owned()));
    Some((tool_id.parse().ok()?, route_in_tool))
}

/// False if it was claimed before.
pub async fn claim_notification(notified: &NotifiedOperations, hash: &OpHash) -> bool {
    claim_notification_of(notified, hash, b"").await
}

/// What happened to the operation, `what`, is claimed apart from what else happens to it.
async fn claim_notification_of(notified: &NotifiedOperations, hash: &OpHash, what: &[u8]) -> bool {
    notified.claim(hash, what).await.unwrap_or_else(|error| {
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

//! What a tool's `notify.js` makes of an operation someone else wrote, shown
//! by the system, unless the person is looking at that tool. Tapping one
//! opens the tool at the route it names, where the system tells the
//! interface of the tap: on a phone.

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::{NotificationExt, PermissionState};
use tool::{NetworkId, Notification};

use crate::tools::Tools;

pub async fn show(app: &AppHandle, tool_id: NetworkId, notification: Notification) {
    if in_front(app, tool_id).await {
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
    #[cfg(feature = "e2e-tests")]
    shown_for_tests(tool_id, &notification);
    if let Err(error) = shown.show() {
        log::warn!("A notification of {tool_id} could not be shown: {error}");
    }
}

/// What an e2e build shows is also written, a line of JSON each, to
/// `notifications-shown.jsonl` in the device's `DATA_DIR`: the tests have no
/// notification server to ask.
#[cfg(feature = "e2e-tests")]
fn shown_for_tests(tool_id: NetworkId, notification: &Notification) {
    use std::io::Write;
    let Ok(data_dir) = std::env::var("DATA_DIR") else {
        return;
    };
    let line = serde_json::json!({ "toolId": tool_id.to_string(), "notification": notification });
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::path::Path::new(&data_dir).join("notifications-shown.jsonl"))
        .and_then(|mut file| writeln!(file, "{line}"));
    if let Err(error) = written {
        log::warn!("The tests can't be told of a notification: {error}");
    }
}

/// The person has the tool open, in a window that has the focus; where the
/// system can't tell focus, open is enough.
async fn in_front(app: &AppHandle, tool_id: NetworkId) -> bool {
    if app.state::<Tools>().node(tool_id).await.is_err() {
        return false;
    }
    #[cfg(desktop)]
    let window = crate::tool_windows::window_of(app, tool_id);
    #[cfg(mobile)]
    let window = app.get_webview_window("main");
    window.is_some_and(|window| window.is_focused().unwrap_or(true))
}

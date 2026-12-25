//! Whether the interface can offer to send an error report: it sends them
//! through the reporting plugin's own commands.

use tauri::{AppHandle, Manager};

use crate::error_reports::SentryReportingPluginRegistered;

/// Not in a build with no Sentry project to send them to.
#[tauri::command]
#[specta::specta]
pub fn can_send_error_reports(app: AppHandle) -> bool {
    app.try_state::<SentryReportingPluginRegistered>().is_some()
}

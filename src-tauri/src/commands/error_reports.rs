use tauri::{AppHandle, Manager};

use crate::error_reports::SentryReportingPluginRegistered;

#[tauri::command]
#[specta::specta]
pub fn can_send_error_reports(app: AppHandle) -> bool {
    app.try_state::<SentryReportingPluginRegistered>().is_some()
}

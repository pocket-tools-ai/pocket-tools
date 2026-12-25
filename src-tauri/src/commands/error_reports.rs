//! Whether the interface can offer to send an error report: it sends them
//! through the reporting plugin's own commands.

/// Not in a build with no Sentry project to send them to.
#[tauri::command]
#[specta::specta]
pub fn can_send_error_reports() -> bool {
    crate::sentry_dsn().is_some()
}

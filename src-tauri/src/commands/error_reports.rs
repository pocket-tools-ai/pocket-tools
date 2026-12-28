use tauri::{AppHandle, Manager};

use super::CommandError;
use crate::{
    crash_outside_rust::{self, CrashOutsideRust},
    error_reports::SentryReportingPluginRegistered,
    filesystem::FileSystem,
};

#[tauri::command]
#[specta::specta]
pub fn can_send_error_reports(app: AppHandle) -> bool {
    app.try_state::<SentryReportingPluginRegistered>().is_some()
}

#[tauri::command]
#[specta::specta]
pub fn last_crash_outside_rust(app: AppHandle) -> Result<Option<CrashOutsideRust>, CommandError> {
    let kept_in = FileSystem::new(&app)?.crashes_outside_rust_dir();
    Ok(crash_outside_rust::read(&kept_in)?)
}

#[tauri::command]
#[specta::specta]
pub fn forget_crash_outside_rust(app: AppHandle) -> Result<(), CommandError> {
    let kept_in = FileSystem::new(&app)?.crashes_outside_rust_dir();
    Ok(crash_outside_rust::forget(&kept_in)?)
}

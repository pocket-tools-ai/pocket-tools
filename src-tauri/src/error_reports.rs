//! What went wrong on a person's device, sent to our Sentry only when they
//! press Send (`tauri-plugin-sentry-reporting`): an error the app told them
//! of, or a panic, which the app offers to send the next time it starts.

use tauri::{AppHandle, Manager};
use tauri_plugin_sentry_reporting::Config;

use crate::filesystem::FileSystem;

/// Managed once the plugin is registered: only then can a report be sent.
pub struct SentryReportingPluginRegistered;

/// Does nothing in a build with no `SENTRY_DSN`. Once registered, the plugin
/// keeps any panic for the next start.
pub fn register_sentry_reporting_plugin(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let Some(dsn) = crate::sentry_dsn() else {
        return Ok(());
    };
    let data_dir = FileSystem::new(app)?.error_reports_dir();
    std::fs::create_dir_all(&data_dir)?;
    app.plugin(tauri_plugin_sentry_reporting::init(Config {
        dsn,
        release: release(),
        environment: crate::environment().to_string(),
        redact: Vec::new(),
        logs_dir: app.path().app_log_dir()?,
        logs_name: "einesdebutxaca.log".to_string(),
        extra_logs_dirs: Vec::new(),
        user_agent: concat!("einesdebutxaca/", env!("CARGO_PKG_VERSION")).to_string(),
        data_dir,
    }))?;
    app.manage(SentryReportingPluginRegistered);
    Ok(())
}

/// The build, as Sentry tells one from another: its version, and its commit
/// if it was built in the repository.
fn release() -> String {
    let version = concat!("einesdebutxaca@", env!("CARGO_PKG_VERSION"));
    match option_env!("GIT_COMMIT") {
        Some(commit) => format!("{version}+{commit}"),
        None => version.to_string(),
    }
}

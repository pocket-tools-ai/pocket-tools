//! Nothing is sent until the person presses Send.

use tauri::{AppHandle, Manager};
use tauri_plugin_sentry_reporting::Config;

use crate::filesystem::FileSystem;

pub struct SentryReportingPluginRegistered;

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

fn release() -> String {
    let version = concat!("einesdebutxaca@", env!("CARGO_PKG_VERSION"));
    match option_env!("GIT_COMMIT") {
        Some(commit) => format!("{version}+{commit}"),
        None => version.to_string(),
    }
}

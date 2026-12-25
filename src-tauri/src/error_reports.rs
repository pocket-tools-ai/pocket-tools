//! What went wrong on a person's device, sent to our Sentry only when they
//! press Send (`tauri-plugin-sentry-reporting`): an error the app told them
//! of, or a panic, which the app offers to send the next time it starts.

use tauri::{AppHandle, Manager};
use tauri_plugin_sentry_reporting::Config;

use crate::filesystem::FileSystem;

/// From now on a panic is kept for the next start to offer, and the
/// interface can send what the person agrees to. Nothing in a build with no
/// Sentry project to send it to.
pub fn offer_to_send(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let Some(dsn) = crate::sentry_dsn() else {
        return Ok(());
    };
    let data_dir = FileSystem::new(app)?.error_reports_dir();
    std::fs::create_dir_all(&data_dir)?;
    app.plugin(tauri_plugin_sentry_reporting::init(Config {
        dsn,
        release: concat!("einesdebutxaca@", env!("CARGO_PKG_VERSION")).to_string(),
        environment: crate::environment().to_string(),
        redact: Vec::new(),
        logs_dir: app.path().app_log_dir()?,
        logs_name: "einesdebutxaca.log".to_string(),
        extra_logs_dirs: Vec::new(),
        user_agent: concat!("einesdebutxaca/", env!("CARGO_PKG_VERSION")).to_string(),
        data_dir,
    }))?;
    Ok(())
}

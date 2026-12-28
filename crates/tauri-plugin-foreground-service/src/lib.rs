//! See `README.md`.

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Runtime, command,
    plugin::{Builder, TauriPlugin},
};

#[cfg(target_os = "android")]
mod android;

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundNotification {
    title: String,
    /// What Android's settings call this kind of notification.
    channel_name: String,
    /// The name of a drawable of the app.
    icon: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[cfg(target_os = "android")]
    #[error(transparent)]
    Android(#[from] tauri::plugin::mobile::PluginInvokeError),
}

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[command]
async fn start<R: Runtime>(
    app: AppHandle<R>,
    notification: ForegroundNotification,
) -> Result<(), Error> {
    #[cfg(target_os = "android")]
    android::service(&app).start(notification).await?;
    #[cfg(not(target_os = "android"))]
    let _ = (app, notification);
    Ok(())
}

#[command]
async fn stop<R: Runtime>(app: AppHandle<R>) -> Result<(), Error> {
    #[cfg(target_os = "android")]
    android::service(&app).stop().await?;
    #[cfg(not(target_os = "android"))]
    let _ = app;
    Ok(())
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("foreground-service")
        .invoke_handler(tauri::generate_handler![start, stop])
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            android::register(_app, _api)?;
            Ok(())
        })
        .build()
}

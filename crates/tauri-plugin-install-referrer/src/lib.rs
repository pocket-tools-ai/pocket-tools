//! See `README.md`.

use tauri::{
    AppHandle, Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

#[cfg(target_os = "android")]
mod android;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[cfg(target_os = "android")]
    #[error(transparent)]
    Android(#[from] tauri::plugin::mobile::PluginInvokeError),
}

pub struct InstallReferrer<R: Runtime> {
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    app: AppHandle<R>,
}

impl<R: Runtime> InstallReferrer<R> {
    /// What the store link carried, until it is marked as handled.
    pub async fn pending(&self) -> Result<Option<String>, Error> {
        #[cfg(target_os = "android")]
        return Ok(android::plugin(&self.app).pending().await?);
        #[cfg(not(target_os = "android"))]
        Ok(None)
    }

    pub async fn mark_as_handled(&self) -> Result<(), Error> {
        #[cfg(target_os = "android")]
        android::plugin(&self.app).mark_as_handled().await?;
        Ok(())
    }
}

pub trait InstallReferrerExt<R: Runtime> {
    fn install_referrer(&self) -> InstallReferrer<R>;
}

impl<R: Runtime, T: Manager<R>> InstallReferrerExt<R> for T {
    fn install_referrer(&self) -> InstallReferrer<R> {
        InstallReferrer {
            app: self.app_handle().clone(),
        }
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("install-referrer")
        .setup(|_app, _api| {
            #[cfg(target_os = "android")]
            android::register(_app, _api)?;
            Ok(())
        })
        .build()
}

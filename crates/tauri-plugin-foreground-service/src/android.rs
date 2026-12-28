use tauri::{
    AppHandle, Manager, Runtime, State,
    plugin::{PluginApi, PluginHandle, mobile::PluginInvokeError},
};

use crate::ForegroundNotification;

pub struct ForegroundService<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> ForegroundService<R> {
    pub async fn start(
        &self,
        notification: ForegroundNotification,
    ) -> Result<(), PluginInvokeError> {
        self.0.run_mobile_plugin_async("start", notification).await
    }

    pub async fn stop(&self) -> Result<(), PluginInvokeError> {
        self.0.run_mobile_plugin_async("stop", ()).await
    }
}

pub fn register<R: Runtime>(
    app: &AppHandle<R>,
    api: PluginApi<R, ()>,
) -> Result<(), PluginInvokeError> {
    let handle = api.register_android_plugin(
        "ai.pockettools.foregroundservice",
        "ForegroundServicePlugin",
    )?;
    app.manage(ForegroundService(handle));
    Ok(())
}

pub fn service<R: Runtime>(app: &AppHandle<R>) -> State<'_, ForegroundService<R>> {
    app.state()
}

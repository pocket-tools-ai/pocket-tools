use serde::Deserialize;
use tauri::{
    AppHandle, Manager, Runtime, State,
    plugin::{PluginApi, PluginHandle, mobile::PluginInvokeError},
};

pub struct InstallReferrerPlugin<R: Runtime>(PluginHandle<R>);

#[derive(Deserialize)]
struct PendingReferrer {
    #[serde(default)]
    referrer: Option<String>,
}

impl<R: Runtime> InstallReferrerPlugin<R> {
    pub async fn pending(&self) -> Result<Option<String>, PluginInvokeError> {
        let pending: PendingReferrer = self.0.run_mobile_plugin_async("pending", ()).await?;
        Ok(pending.referrer)
    }

    pub async fn mark_as_handled(&self) -> Result<(), PluginInvokeError> {
        self.0.run_mobile_plugin_async("markAsHandled", ()).await
    }
}

pub fn register<R: Runtime>(
    app: &AppHandle<R>,
    api: PluginApi<R, ()>,
) -> Result<(), PluginInvokeError> {
    let handle =
        api.register_android_plugin("ai.pockettools.installreferrer", "InstallReferrerPlugin")?;
    app.manage(InstallReferrerPlugin(handle));
    Ok(())
}

pub fn plugin<R: Runtime>(app: &AppHandle<R>) -> State<'_, InstallReferrerPlugin<R>> {
    app.state()
}

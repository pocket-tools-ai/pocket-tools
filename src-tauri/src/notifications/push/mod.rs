//! Pushes from the relay, on a phone: the device keeps its FCM token and the
//! topics it follows registered there, and a push for an operation is turned
//! into what the tool's notification makes of it.

mod followed_topics;
#[cfg(target_os = "android")]
mod handler;

use std::{sync::OnceLock, time::Duration};

use supabase_relay::Supabase;
use tauri::{AppHandle, Listener};
use tauri_plugin_notification::{NotificationExt, PermissionState};
use tokio::sync::watch;

use crate::app_state::AppState;
use followed_topics::keep_followed_topics_pushed;

/// The app, once it has started in this process: a push that comes before,
/// or with no app on screen, is handled without it.
static RUNNING_APP: OnceLock<AppHandle> = OnceLock::new();

const SHORTEST_RETRY: Duration = Duration::from_secs(2);
const LONGEST_RETRY: Duration = Duration::from_secs(5 * 60);

/// Keeps the relay pushing this device for as long as the app runs.
pub fn start_push_registration(app: &AppHandle, state: &'static AppState) {
    let _ = RUNNING_APP.set(app.clone());
    let Some(supabase) = state.supabase.clone() else {
        return;
    };
    tauri::async_runtime::spawn(keep_token_registered(app.clone(), supabase.clone()));
    tauri::async_runtime::spawn(keep_followed_topics_pushed(state.tools.clone(), supabase));
}

/// Registered now, so a token the relay lost comes back, and again each
/// time FCM gives the device a new one.
async fn keep_token_registered(app: AppHandle, supabase: Supabase) {
    ask_to_notify(&app).await;
    let (new_token, mut token_changed) = watch::channel(());
    app.listen("notification://new-fcm-token", move |_| {
        new_token.send_replace(());
    });
    let mut retry = SHORTEST_RETRY;
    loop {
        match register_token(&app, &supabase).await {
            Ok(()) => {
                retry = SHORTEST_RETRY;
                if token_changed.changed().await.is_err() {
                    return;
                }
            }
            Err(error) => {
                log::warn!("The push token could not be registered: {error}");
                tokio::select! {
                    () = tokio::time::sleep(retry) => {}
                    _ = token_changed.changed() => {}
                }
                retry = (retry * 2).min(LONGEST_RETRY);
            }
        }
    }
}

async fn register_token(
    app: &AppHandle,
    supabase: &Supabase,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let asking = app.clone();
    // A call into the plugin's Kotlin side, which blocks.
    let token = tauri::async_runtime::spawn_blocking(move || {
        asking.notification().register_for_push_notifications()
    })
    .await??;
    supabase.register_push_token(&token).await?;
    log::info!("The relay has this device's push token");
    Ok(())
}

/// Asks the person once, as the app first starts: a push shows nothing
/// without their yes, and no notification may ask while the app is closed.
async fn ask_to_notify(app: &AppHandle) {
    let asking = app.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let notifications = asking.notification();
        if let Ok(PermissionState::Prompt | PermissionState::PromptWithRationale) =
            notifications.permission_state()
        {
            let _ = notifications.request_permission();
        }
    })
    .await;
}

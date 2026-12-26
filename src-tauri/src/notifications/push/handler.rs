//! What Android's FCM service calls for each push, in the app's process,
//! with or without the app on screen.

use std::{path::PathBuf, time::Duration};

// What the plugin's macros expand to names them unqualified.
use jni::{JNIEnv, objects::JClass};
use serde_json::Value;
use tauri_plugin_notification::{NotificationData, ReceivePushNotificationContext};
use tool::{Notification, OpHash, ToolId, TopicId};

use super::RUNNING_APP;
use crate::{
    app_state::AppState,
    filesystem::FileSystem,
    notifications::{claim_notification, is_person_looking_at_route, tap_target_extra},
};

/// How long a push may take to bring its operation in: Android lets go of
/// a process woken for a push not long after.
const BRINGING_LIMIT: Duration = Duration::from_secs(25);

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Comes as a notification, the shape the plugin reads a push as: its title
/// `network.topic`, its body the operation's hash.
struct PushedOperation {
    tool_id: ToolId,
    topic: TopicId,
    hash: OpHash,
}

impl PushedOperation {
    fn read(push: &NotificationData) -> Option<PushedOperation> {
        let (tool_id, topic) = push.title.as_deref()?.split_once('.')?;
        Some(PushedOperation {
            tool_id: tool_id.parse().ok()?,
            topic: topic.parse().ok()?,
            hash: push.body.as_deref()?.parse().ok()?,
        })
    }
}

#[tauri_plugin_notification::receive_push_notification]
pub fn receive_push_notification(
    push: NotificationData,
    context: ReceivePushNotificationContext,
) -> Option<NotificationData> {
    crate::logging::log_to_the_system_unless_the_app_does();
    let Some(pushed) = PushedOperation::read(&push) else {
        log::warn!("A push names no operation: {push:?}");
        return None;
    };
    log::info!(
        "A push for {} in topic {} of {}",
        pushed.hash,
        pushed.topic,
        pushed.tool_id
    );
    // The thread FCM calls on has a small stack, too small for opening a
    // node.
    let handling = std::thread::Builder::new()
        .name("push".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(move || {
            tauri::async_runtime::block_on(notification_to_show_for_push(pushed, context.data_dir))
        });
    match handling.map(std::thread::JoinHandle::join) {
        Ok(Ok(Ok(shown))) => shown,
        Ok(Ok(Err(error))) => {
            log::warn!("A push could not be handled: {error}");
            None
        }
        Ok(Err(_)) | Err(_) => {
            log::error!("A push's handler failed to run");
            None
        }
    }
}

/// What Android shows while a push is handled, as the plugin keeps the
/// process in the foreground meanwhile.
#[tauri_plugin_notification::fetching_push_notification_data]
pub fn fetching_push_notification_data(
    _context: ReceivePushNotificationContext,
) -> NotificationData {
    NotificationData {
        title: Some("Eines de Butxaca".to_string()),
        ..Default::default()
    }
}

/// What the tool makes of the pushed operation, once it has come: nothing
/// for a tool no longer here, or if something showed it already, or if the
/// person is looking at where it opens.
async fn notification_to_show_for_push(
    pushed: PushedOperation,
    data_dir: PathBuf,
) -> Result<Option<NotificationData>, Error> {
    let state = AppState::get_or_open(FileSystem::from_app_data_dir(data_dir)?).await?;
    let tool = state.tools.compiled_tool(pushed.tool_id).await?;
    let bringing = state
        .tools
        .with_node(tool, async |node| {
            let once_valid = node.notification_once_valid(&pushed.topic, &pushed.hash);
            tokio::time::timeout(BRINGING_LIMIT, once_valid).await
        })
        .await?;
    let Ok(notification) = bringing else {
        log::warn!("The operation {} a push named never came", pushed.hash);
        return Ok(None);
    };
    let Some(notification) = notification? else {
        log::info!("The tool tells nothing of {}", pushed.hash);
        return Ok(None);
    };
    if !claim_notification(&state.notified, &pushed.hash).await {
        log::info!("{} was shown already", pushed.hash);
        return Ok(None);
    }
    if let Some(app) = RUNNING_APP.get()
        && is_person_looking_at_route(app, pushed.tool_id, notification.route.as_deref()).await
    {
        log::info!("{} is not shown: the person is looking at it", pushed.hash);
        return Ok(None);
    }
    log::info!("Showing {}", pushed.hash);
    Ok(Some(as_push_notification_data(
        pushed.tool_id,
        notification,
    )))
}

fn as_push_notification_data(tool_id: ToolId, notification: Notification) -> NotificationData {
    let extra = tap_target_extra(tool_id, &notification)
        .into_iter()
        .map(|(key, value)| (key.to_string(), Value::String(value)))
        .collect();
    NotificationData {
        title: Some(notification.title),
        body: Some(notification.body),
        group: notification.thread,
        extra,
        auto_cancel: true,
        ..Default::default()
    }
}

//! Runs in the app's process, with or without the app on screen.

use std::{path::PathBuf, sync::Arc, time::Duration};

// What the plugin's macros expand to names them unqualified.
use jni::{JNIEnv, objects::JClass};
use tauri::Manager;
use tauri_plugin_notification::{NotificationData, ReceivePushNotificationContext};
use tool::{NetworkId, Notification, OpHash, Tool, ToolId, TopicId};

use super::RUNNING_APP;
use crate::{
    app_state::AppState,
    filesystem::FileSystem,
    notifications::{
        app_route, claim_notification, is_person_looking_at_route,
        requests::{
            Language, NotificationLanguage, NotificationOfRequest, claim_request_news,
            notification_of,
        },
        tool_icon::tool_icon_as_base64_png,
    },
};

/// Android lets go of a process woken for a push not long after.
const BRINGING_LIMIT: Duration = Duration::from_secs(25);

/// The plugin reads its icon from `tauri.conf.json` only while the app runs.
const NOTIFICATION_ICON: &str = "ic_notification";

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Comes as a notification, the shape the plugin reads a push as: its title
/// `network.topic`, its body the operation's hash.
struct PushedOperation {
    network_id: NetworkId,
    topic: TopicId,
    hash: OpHash,
}

impl PushedOperation {
    fn read(push: &NotificationData) -> Option<PushedOperation> {
        let (network_id, topic) = push.title.as_deref()?.split_once('.')?;
        Some(PushedOperation {
            network_id: network_id.parse().ok()?,
            topic: topic.parse().ok()?,
            hash: push.body.as_deref()?.parse().ok()?,
        })
    }

    fn tool_id(&self) -> ToolId {
        self.network_id.tool_id()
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
        pushed.tool_id()
    );
    // FCM calls on a thread whose stack is too small for opening a node.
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

/// Android shows this while a push is handled, to keep the process in the foreground. It shows the
/// app's name, in the phone's language, over it.
#[tauri_plugin_notification::fetching_push_notification_data]
pub fn fetching_push_notification_data(
    _context: ReceivePushNotificationContext,
) -> NotificationData {
    crate::i18n::init_i18n();
    NotificationData {
        title: Some(sonix_i18n::t!("push_checking_for_messages")),
        icon: Some(NOTIFICATION_ICON.to_string()),
        ..Default::default()
    }
}

async fn notification_to_show_for_push(
    pushed: PushedOperation,
    data_dir: PathBuf,
) -> Result<Option<NotificationData>, Error> {
    let state = AppState::get_or_open(FileSystem::from_app_data_dir(data_dir)?).await?;
    let tool = state.tools.compiled_tool(pushed.tool_id()).await?;
    if pushed.topic == tool.versions_topic_id() {
        return request_to_show_for_push(pushed, state, tool).await;
    }
    let bringing = state
        .tools
        .with_node(tool, async |node| {
            let preferred = state.tools.preferred_languages();
            let once_valid = node.notification_once_valid(&pushed.topic, &pushed.hash, &preferred);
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
        && is_person_looking_at_route(app, pushed.tool_id(), notification.route.as_deref()).await
    {
        log::info!("{} is not shown: the person is looking at it", pushed.hash);
        return Ok(None);
    }
    log::info!("Showing {}", pushed.hash);
    Ok(Some(NotificationData {
        large_icon_bytes: tool_icon_as_base64_png(&state.tools, pushed.tool_id()).await,
        ..as_push_notification_data(pushed.tool_id(), notification)
    }))
}

/// The versions topic is followed for what it says of requests: the rest shows nothing.
async fn request_to_show_for_push(
    pushed: PushedOperation,
    state: &AppState,
    tool: Arc<Tool>,
) -> Result<Option<NotificationData>, Error> {
    let tool_id = pushed.tool_id();
    let bringing = state
        .tools
        .with_node(tool, async |node| {
            let once_valid = node.request_news_once_valid(pushed.hash);
            tokio::time::timeout(BRINGING_LIMIT, once_valid).await
        })
        .await?;
    let Ok(request) = bringing else {
        log::warn!("The operation {} a push named never came", pushed.hash);
        return Ok(None);
    };
    let Some(request) = request? else {
        log::info!("{} says nothing of a request to the person", pushed.hash);
        return Ok(None);
    };
    if state.tools.has_looked_at(tool_id, &request) {
        log::info!("{} was seen already", pushed.hash);
        return Ok(None);
    }
    let language = match RUNNING_APP.get() {
        Some(app) => app.state::<NotificationLanguage>().get(),
        None => Language::of_the_device(),
    };
    let notification = notification_of(&state.tools, tool_id, &request, language).await?;
    if !claim_request_news(&state.notified, &request).await {
        log::info!("{} was shown already", pushed.hash);
        return Ok(None);
    }
    log::info!("Showing {}", pushed.hash);
    let NotificationOfRequest { title, body, route } = notification;
    Ok(Some(NotificationData {
        large_icon_bytes: tool_icon_as_base64_png(&state.tools, tool_id).await,
        route: Some(route),
        title: Some(title),
        body: Some(body),
        icon: Some(NOTIFICATION_ICON.to_string()),
        auto_cancel: true,
        ..Default::default()
    }))
}

fn as_push_notification_data(tool_id: ToolId, notification: Notification) -> NotificationData {
    NotificationData {
        route: Some(app_route(tool_id, notification.route.as_deref())),
        title: Some(notification.title),
        body: Some(notification.body),
        icon: Some(NOTIFICATION_ICON.to_string()),
        group: notification.thread,
        auto_cancel: true,
        ..Default::default()
    }
}

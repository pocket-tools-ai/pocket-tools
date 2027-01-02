//! Runs in the app's process, with or without the app on screen.

use std::{path::PathBuf, sync::Arc, time::Duration};

// What the plugin's macros expand to names them unqualified.
use jni::{JNIEnv, objects::JClass};
use tauri::Manager;
use tauri_plugin_notification::{NotificationData, ReceivePushNotificationContext};
use tool::{NetworkId, OpHash, Tool, ToolId, TopicId};
use tool_node::{ToolNode, ToolNodeError};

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
    let shown = if pushed.topic == tool.versions_topic_id() {
        request_notification(&pushed, state, tool).await?
    } else {
        tool_notification(&pushed, state, tool).await?
    };
    let Some(shown) = shown else {
        return Ok(None);
    };
    log::info!("Showing {}", pushed.hash);
    Ok(Some(NotificationData {
        large_icon_bytes: tool_icon_as_base64_png(&state.tools, pushed.tool_id()).await,
        icon: Some(NOTIFICATION_ICON.to_string()),
        auto_cancel: true,
        ..shown
    }))
}

/// What `read` makes of the operation once it is here. None if it never comes.
async fn once_brought<T>(
    pushed: &PushedOperation,
    state: &AppState,
    tool: Arc<Tool>,
    read: impl AsyncFnOnce(&ToolNode) -> Result<Option<T>, ToolNodeError>,
) -> Result<Option<T>, Error> {
    let bringing = state.tools.with_node(tool, async |node| {
        tokio::time::timeout(BRINGING_LIMIT, read(node)).await
    });
    let Ok(read) = bringing.await? else {
        log::warn!("The operation {} a push named never came", pushed.hash);
        return Ok(None);
    };
    let read = read?;
    if read.is_none() {
        log::info!("There is nothing to tell of {}", pushed.hash);
    }
    Ok(read)
}

async fn tool_notification(
    pushed: &PushedOperation,
    state: &AppState,
    tool: Arc<Tool>,
) -> Result<Option<NotificationData>, Error> {
    let preferred = state.tools.preferred_languages();
    let notification = once_brought(pushed, state, tool, async |node| {
        node.notification_once_valid(&pushed.topic, &pushed.hash, &preferred)
            .await
    });
    let Some(notification) = notification.await? else {
        return Ok(None);
    };
    if !claim_notification(&state.notified, &pushed.hash).await {
        log::info!("{} was shown already", pushed.hash);
        return Ok(None);
    }
    let route = notification.route.as_deref();
    if let Some(app) = RUNNING_APP.get()
        && is_person_looking_at_route(app, pushed.tool_id(), route).await
    {
        log::info!("{} is not shown: the person is looking at it", pushed.hash);
        return Ok(None);
    }
    Ok(Some(NotificationData {
        route: Some(app_route(pushed.tool_id(), route)),
        title: Some(notification.title),
        body: Some(notification.body),
        group: notification.thread,
        ..Default::default()
    }))
}

/// The versions topic is followed for what it says of requests.
async fn request_notification(
    pushed: &PushedOperation,
    state: &AppState,
    tool: Arc<Tool>,
) -> Result<Option<NotificationData>, Error> {
    let tool_id = pushed.tool_id();
    let news = once_brought(pushed, state, tool, async |node| {
        node.request_news_once_valid(pushed.hash).await
    });
    let Some(news) = news.await? else {
        return Ok(None);
    };
    let language = match RUNNING_APP.get() {
        Some(app) => app.state::<NotificationLanguage>().get(),
        None => Language::of_the_device(),
    };
    let NotificationOfRequest { title, body, route } =
        notification_of(&state.tools, tool_id, &news, language).await?;
    if state.tools.is_answer_seen(tool_id, &news)
        || !claim_request_news(&state.notified, &news).await
    {
        log::info!("{} was seen or shown already", pushed.hash);
        return Ok(None);
    }
    Ok(Some(NotificationData {
        route: Some(route),
        title: Some(title),
        body: Some(body),
        ..Default::default()
    }))
}

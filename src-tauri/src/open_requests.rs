//! What the system opens the app with: a tool file someone tapped, a tool's
//! link, a tool's notification. Each waits here until the UI takes it, and
//! is taken once: the app may still be starting when it arrives, and a
//! webview that loads again must not open it again. The deep-link plugin
//! keeps the link that started the app for as long as the app runs, so a
//! link is let through once.

use std::{collections::HashSet, sync::Mutex};

use serde::Serialize;
use tauri::{AppHandle, Listener, Manager, Url};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_specta::Event;
use tool::ToolId;

use crate::{commands::CommandError, tool_files_of_the_system::is_tool_file};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OpenRequest {
    /// A tool's link: the tool, to install, or to open if it is installed.
    ToolLink { link: String },
    /// A tool file, the same.
    ToolFile { file: String },
    /// A tool's notification that was tapped: the tool, where it says.
    Notification {
        tool_id: ToolId,
        route: Option<String>,
    },
    /// A tool that went wrong in its own window, which has no way to the
    /// coding agent, and what to ask it.
    ToolToFix { tool_id: ToolId, request: String },
}

/// Tells the UI to take what just arrived.
#[derive(Serialize, Clone, specta::Type, Event)]
pub struct OpenRequestArrived;

#[derive(Default)]
pub struct OpenRequestQueue(Mutex<QueuedOpenings>);

#[derive(Default)]
struct QueuedOpenings {
    waiting: Vec<OpenRequest>,
    links_handed_over: HashSet<String>,
}

impl OpenRequestQueue {
    /// Says whether anything was added: one already waiting is not again,
    /// as when a tap is told both ways as it starts the app.
    fn add(&self, opened: impl IntoIterator<Item = OpenRequest>) -> bool {
        let mut queue = self.lock();
        let mut added = false;
        for opened in opened {
            if !queue.waiting.contains(&opened) {
                queue.waiting.push(opened);
                added = true;
            }
        }
        added
    }

    /// The tool files among `urls`, kept: links are the deep-link plugin's.
    pub fn add_files(&self, urls: impl IntoIterator<Item = Url>) -> bool {
        self.add(
            urls.into_iter()
                .filter(is_tool_file)
                .map(open_request_for_url),
        )
    }

    /// Each link opened, even one opened before: the person opened it again.
    fn add_links(&self, links: impl IntoIterator<Item = Url>) -> bool {
        let links: Vec<Url> = links.into_iter().collect();
        self.lock()
            .links_handed_over
            .extend(links.iter().map(Url::to_string));
        self.add(links.into_iter().map(open_request_for_url))
    }

    /// Everything waiting, after the link the app was opened with if no
    /// event handed it over yet: none tells of the one that started the app,
    /// nor of one an Android activity the system made again was made for.
    /// The plugin keeps it for as long as the app runs, so it is let through
    /// once.
    fn take(&self, current_links: Vec<Url>) -> Vec<OpenRequest> {
        let mut queue = self.lock();
        let not_handed_over: Vec<OpenRequest> = current_links
            .into_iter()
            .filter(|link| queue.links_handed_over.insert(link.to_string()))
            .map(open_request_for_url)
            .collect();
        queue.waiting.splice(0..0, not_handed_over);
        std::mem::take(&mut queue.waiting)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, QueuedOpenings> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// On some systems the deep-link plugin hands over files too.
fn open_request_for_url(url: Url) -> OpenRequest {
    if is_tool_file(&url) {
        OpenRequest::ToolFile { file: url.into() }
    } else {
        OpenRequest::ToolLink { link: url.into() }
    }
}

fn notify_ui_if_added(app: &AppHandle, added: bool) {
    if added {
        let _ = OpenRequestArrived.emit(app);
    }
}

/// Keeps the tool files among `urls`, and tells the UI.
pub fn queue_tool_files(app: &AppHandle, urls: impl IntoIterator<Item = Url>) {
    notify_ui_if_added(app, app.state::<OpenRequestQueue>().add_files(urls));
}

/// Keeps what the system opens the app with from now on.
pub fn start_queueing_open_requests(app: &AppHandle) {
    let handle = app.clone();
    app.deep_link().on_open_url(move |event| {
        let added = handle.state::<OpenRequestQueue>().add_links(event.urls());
        notify_ui_if_added(&handle, added);
    });
    // No event may tell of the tap that started the app: read before
    // listening, and one told both ways waits once.
    #[cfg(mobile)]
    {
        use tauri_plugin_notification::NotificationExt;
        if let Some(launching) = app.notification().get_launching_notification_action() {
            let tapped = Tapped {
                action_id: launching.action_id,
                notification: TappedNotification {
                    extra: launching.notification.extra,
                },
            };
            notification_tapped(app, tapped);
        }
    }
    // Only a phone tells of taps.
    let handle = app.clone();
    app.listen(
        "notification://action-performed",
        move |event| match serde_json::from_str::<Tapped>(event.payload()) {
            Ok(tapped) => notification_tapped(&handle, tapped),
            Err(error) => log::warn!("A notification's tap could not be read: {error}"),
        },
    );
}

/// What the notification plugin says of a tap, as much as is read of it.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tapped {
    action_id: String,
    notification: TappedNotification,
}

#[derive(serde::Deserialize)]
struct TappedNotification {
    #[serde(default)]
    extra: std::collections::HashMap<String, serde_json::Value>,
}

impl Tapped {
    /// The tool and place a notification shown by `notifications::show`
    /// or a push's handler opens; nothing for another action than tapping.
    fn tapped_notification_to_open(&self) -> Option<OpenRequest> {
        if self.action_id != "tap" {
            return None;
        }
        let extra = &self.notification.extra;
        let text = |key: &str| extra.get(key).and_then(|value| value.as_str());
        Some(OpenRequest::Notification {
            tool_id: text("toolId")?.parse().ok()?,
            route: text("route").map(str::to_string),
        })
    }
}

fn notification_tapped(app: &AppHandle, tapped: Tapped) {
    if let Some(opened) = tapped.tapped_notification_to_open() {
        notify_ui_if_added(app, app.state::<OpenRequestQueue>().add([opened]));
    }
}

/// Opens the editor in the launcher's window, from a tool's own.
#[tauri::command]
#[specta::specta]
pub fn fix_tool_in_launcher(
    app: AppHandle,
    tool_id: ToolId,
    request: String,
) -> Result<(), CommandError> {
    let launcher = app
        .get_webview_window("main")
        .ok_or("the launcher is closed")?;
    let to_fix = OpenRequest::ToolToFix { tool_id, request };
    notify_ui_if_added(&app, app.state::<OpenRequestQueue>().add([to_fix]));
    #[cfg(desktop)]
    let _ = launcher.unminimize();
    let _ = launcher.set_focus();
    Ok(())
}

/// What the system opened the app with since the UI last took it.
#[tauri::command]
#[specta::specta]
pub fn take_open_requests(
    app: AppHandle,
    queue: tauri::State<'_, OpenRequestQueue>,
) -> Vec<OpenRequest> {
    // Read before taking the lock: it is a call into the plugin.
    let current_links = app.deep_link().get_current().unwrap_or_else(|error| {
        log::warn!("The link the app opened with could not be read: {error}");
        None
    });
    queue.take(current_links.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(n: u8) -> Url {
        Url::parse(&format!("https://eina.einesdebutxaca.cat/{n}")).unwrap()
    }

    #[test]
    fn only_tool_files_are_kept_as_files() {
        let queue = OpenRequestQueue::default();
        assert!(!queue.add_files([Url::parse("https://einesdebutxaca.cat/").unwrap()]));
        let file = Url::parse("file:///tmp/compra.tool").unwrap();
        assert!(queue.add_files([file.clone()]));
        // The deep-link plugin may tell of it as well: it waits once.
        assert!(!queue.add_links([file.clone()]));
        let opened = OpenRequest::ToolFile { file: file.into() };
        assert_eq!(queue.take(Vec::new()), [opened]);
        assert_eq!(queue.take(Vec::new()), []);
    }

    #[test]
    fn the_link_the_app_started_with_is_taken_once() {
        let queue = OpenRequestQueue::default();
        assert_eq!(queue.take(vec![link(1)]), [open_request_for_url(link(1))]);
        // As a webview loaded again asks, with the plugin still holding it.
        assert_eq!(queue.take(vec![link(1)]), []);
    }

    #[test]
    fn a_link_handed_over_is_not_taken_again_as_the_current_one() {
        let queue = OpenRequestQueue::default();
        assert!(queue.add_links([link(2)]));
        // Opened twice before the UI took it: one is enough.
        assert!(!queue.add_links([link(2)]));
        assert_eq!(queue.take(vec![link(2)]), [open_request_for_url(link(2))]);
        assert_eq!(queue.take(vec![link(2)]), []);
    }

    #[test]
    fn a_link_opened_again_opens_again() {
        let queue = OpenRequestQueue::default();
        assert_eq!(queue.take(vec![link(4)]), [open_request_for_url(link(4))]);
        assert!(queue.add_links([link(4)]));
        assert_eq!(queue.take(vec![link(4)]), [open_request_for_url(link(4))]);
    }

    #[test]
    fn a_tap_told_both_ways_waits_once() {
        let queue = OpenRequestQueue::default();
        let tapped = OpenRequest::Notification {
            tool_id: ToolId::from([3; 32]),
            route: None,
        };
        assert!(queue.add([tapped.clone()]));
        assert!(!queue.add([tapped.clone()]));
        assert_eq!(queue.take(Vec::new()), [tapped]);
    }

    #[test]
    fn a_tap_opens_the_tool_where_its_notification_says() {
        let tool_id = ToolId::from([2; 32]);
        let tap = |action: &str| {
            serde_json::from_value::<Tapped>(serde_json::json!({
                "actionId": action,
                "notification": { "id": 7, "extra": {
                    "toolId": tool_id.to_string(), "route": "/item/pa/",
                } },
            }))
            .unwrap()
        };
        assert_eq!(
            tap("tap").tapped_notification_to_open(),
            Some(OpenRequest::Notification {
                tool_id,
                route: Some("/item/pa/".to_string()),
            })
        );
        assert_eq!(tap("dismiss").tapped_notification_to_open(), None);
    }

    #[test]
    fn the_link_the_app_started_with_comes_before_what_came_after() {
        let queue = OpenRequestQueue::default();
        let tapped = OpenRequest::Notification {
            tool_id: ToolId::from([1; 32]),
            route: None,
        };
        queue.add([tapped.clone()]);
        assert_eq!(
            queue.take(vec![link(3)]),
            [open_request_for_url(link(3)), tapped]
        );
    }
}

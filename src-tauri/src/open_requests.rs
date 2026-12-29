//! Each request waits until the UI takes it, and is taken once: the app may still be starting when
//! it arrives, and a webview that loads again must not open it again.

use std::{collections::HashSet, sync::Mutex};

use serde::Serialize;
use tauri::{AppHandle, Listener, Manager, Url};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_install_referrer::InstallReferrerExt;
use tauri_specta::Event;
use tool::{OpHash, ToolId};

use crate::{
    commands::CommandError,
    links::tool_link_in_referrer,
    notifications::{change_requests::parse_requests_route, parse_app_route},
    opened_tool_files::is_tool_file,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OpenRequest {
    ToolLink {
        link: String,
    },
    ToolFile {
        file: String,
    },
    Notification {
        tool_id: ToolId,
        route: Option<String>,
    },
    ChangeRequestNotification {
        tool_id: ToolId,
        change_request: OpHash,
    },
    /// From the tool's own window, which has no way to the coding agent.
    ToolToFix {
        tool_id: ToolId,
        request: String,
    },
}

#[derive(Serialize, Clone, specta::Type, Event)]
pub struct OpenRequestArrived;

#[derive(Default)]
pub struct OpenRequestQueue(Mutex<QueuedOpenRequests>);

#[derive(Default)]
struct QueuedOpenRequests {
    waiting: Vec<OpenRequest>,
    links_handed_over: HashSet<String>,
    /// The link to the tool the app was installed for.
    installed_for: Option<OpenRequest>,
}

impl OpenRequestQueue {
    /// False if all were waiting already, as when a tap is told both ways as it starts the app.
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

    /// Leaves links to the deep-link plugin.
    pub fn add_files(&self, urls: impl IntoIterator<Item = Url>) -> bool {
        self.add(
            urls.into_iter()
                .filter(is_tool_file)
                .map(open_request_for_url),
        )
    }

    /// Even links opened before: the person opened them again.
    fn add_links(&self, links: impl IntoIterator<Item = Url>) -> bool {
        let links: Vec<Url> = links.into_iter().collect();
        self.lock()
            .links_handed_over
            .extend(links.iter().map(Url::to_string));
        self.add(links.into_iter().map(open_request_for_url))
    }

    fn add_link_installed_for(&self, link: Url) -> bool {
        let opened = open_request_for_url(link);
        self.lock().installed_for = Some(opened.clone());
        self.add([opened])
    }

    fn has_what_it_was_installed_for(&self, taken: &[OpenRequest]) -> bool {
        self.lock()
            .installed_for
            .as_ref()
            .is_some_and(|installed_for| taken.contains(installed_for))
    }

    /// `current_links` has the link that started the app, or for which Android made its activity
    /// again: no event tells of it, and the plugin keeps it for as long as the app runs, so it
    /// is let through once.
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

    fn lock(&self) -> std::sync::MutexGuard<'_, QueuedOpenRequests> {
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

pub fn queue_tool_files(app: &AppHandle, urls: impl IntoIterator<Item = Url>) {
    notify_ui_if_added(app, app.state::<OpenRequestQueue>().add_files(urls));
}

/// On Android, the first time: whoever came from a tool's page without the app is offered that
/// tool, with nothing to go back for.
async fn queue_tool_the_app_was_installed_for(app: AppHandle) {
    match app.install_referrer().pending().await {
        Ok(Some(referrer)) => match tool_link_in_referrer(&referrer) {
            Some(link) => {
                let added = app.state::<OpenRequestQueue>().add_link_installed_for(link);
                notify_ui_if_added(&app, added);
            }
            None => forget_what_it_was_installed_for(&app).await,
        },
        Ok(None) => {}
        Err(error) => log::warn!("What the app was installed for could not be read: {error}"),
    }
}

async fn forget_what_it_was_installed_for(app: &AppHandle) {
    if let Err(error) = app.install_referrer().mark_as_handled().await {
        log::warn!("What the app was installed for will be offered again: {error}");
    }
}

pub fn start_queueing_open_requests(app: &AppHandle) {
    tauri::async_runtime::spawn(queue_tool_the_app_was_installed_for(app.clone()));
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
            let tapped = NotificationTap {
                action_id: launching.action_id,
                notification: TappedNotification {
                    route: launching.notification.route,
                },
            };
            notification_tapped(app, tapped);
        }
    }
    let handle = app.clone();
    app.listen(
        "notification://action-performed",
        move |event| match serde_json::from_str::<NotificationTap>(event.payload()) {
            Ok(tapped) => notification_tapped(&handle, tapped),
            Err(error) => log::warn!("A notification's tap could not be read: {error}"),
        },
    );
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotificationTap {
    action_id: String,
    notification: TappedNotification,
}

#[derive(serde::Deserialize)]
struct TappedNotification {
    route: Option<String>,
}

impl NotificationTap {
    fn tapped_notification_to_open(&self) -> Option<OpenRequest> {
        if self.action_id != "tap" {
            return None;
        }
        let tapped_route = self.notification.route.as_deref()?;
        if let Some((tool_id, change_request)) = parse_requests_route(tapped_route) {
            return Some(OpenRequest::ChangeRequestNotification {
                tool_id,
                change_request,
            });
        }
        let (tool_id, route) = parse_app_route(tapped_route)?;
        Some(OpenRequest::Notification { tool_id, route })
    }
}

fn notification_tapped(app: &AppHandle, tapped: NotificationTap) {
    if let Some(opened) = tapped.tapped_notification_to_open() {
        notify_ui_if_added(app, app.state::<OpenRequestQueue>().add([opened]));
    }
}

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
    let taken = queue.take(current_links.unwrap_or_default());
    // Not before: the app may be closed while it still asks who the person is.
    if queue.has_what_it_was_installed_for(&taken) {
        tauri::async_runtime::spawn(async move { forget_what_it_was_installed_for(&app).await });
    }
    taken
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::app_route;

    fn link(n: u8) -> Url {
        Url::parse(&format!("https://eina.einesdebutxaca.cat/{n}")).unwrap()
    }

    #[test]
    fn only_tool_files_are_kept_as_files() {
        let queue = OpenRequestQueue::default();
        assert!(!queue.add_files([Url::parse("https://einesdebutxaca.cat/").unwrap()]));
        let file = Url::parse("file:///tmp/compra.tool").unwrap();
        assert!(queue.add_files([file.clone()]));
        assert!(!queue.add_links([file.clone()]));
        let opened = OpenRequest::ToolFile { file: file.into() };
        assert_eq!(queue.take(Vec::new()), [opened]);
        assert_eq!(queue.take(Vec::new()), []);
    }

    #[test]
    fn the_link_the_app_started_with_is_taken_once() {
        let queue = OpenRequestQueue::default();
        assert_eq!(queue.take(vec![link(1)]), [open_request_for_url(link(1))]);
        assert_eq!(queue.take(vec![link(1)]), []);
    }

    #[test]
    fn a_link_handed_over_is_not_taken_again_as_the_current_one() {
        let queue = OpenRequestQueue::default();
        assert!(queue.add_links([link(2)]));
        assert!(!queue.add_links([link(2)]));
        assert_eq!(queue.take(vec![link(2)]), [open_request_for_url(link(2))]);
        assert_eq!(queue.take(vec![link(2)]), []);
    }

    #[test]
    fn what_the_app_was_installed_for_is_known_once_taken() {
        let queue = OpenRequestQueue::default();
        assert!(queue.add_links([link(5)]));
        let taken = queue.take(Vec::new());
        assert!(!queue.has_what_it_was_installed_for(&taken));
        assert!(queue.add_link_installed_for(link(6)));
        let taken = queue.take(Vec::new());
        assert_eq!(taken, [open_request_for_url(link(6))]);
        assert!(queue.has_what_it_was_installed_for(&taken));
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
        let opened_by = |action: &str, route: &str| {
            serde_json::from_value::<NotificationTap>(serde_json::json!({
                "actionId": action,
                "notification": { "id": 7, "route": route },
            }))
            .unwrap()
            .tapped_notification_to_open()
        };
        for route_in_tool in [None, Some("/item/pa & oli?/?ordre=nom#àpat")] {
            let route = app_route(tool_id, route_in_tool);
            assert_eq!(
                opened_by("tap", &route),
                Some(OpenRequest::Notification {
                    tool_id,
                    route: route_in_tool.map(str::to_string),
                })
            );
            assert_eq!(opened_by("dismiss", &route), None);
        }
        // As the plugin's tap on several notifications bundled into one says.
        assert_eq!(opened_by("tap", "/"), None);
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

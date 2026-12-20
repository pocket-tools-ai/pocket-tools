//! Where in a tool the person is, asked of the window showing it as a
//! notification comes in: only the tool knows, and it tells only the page
//! that frames it.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, EventTarget, WebviewWindow};
use tauri_specta::Event;
use tokio::sync::oneshot;
use tool::NetworkId;

/// A window that shows no page of the tool says nothing, and one busy
/// elsewhere may not answer: past this the notification shows.
const ANSWERED_WITHIN: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct AskingWhere {
    last_asked: AtomicU32,
    waiting: Mutex<HashMap<u32, oneshot::Sender<Option<String>>>>,
}

/// The window is asked where in `tool_id` the person is, and answers with
/// `here_in_tool` and the same `asked`.
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct WhereInToolAsked {
    pub asked: u32,
    pub tool_id: NetworkId,
}

impl AskingWhere {
    /// The route of `tool_id` that `window` has on screen, or none if it
    /// shows another page or doesn't answer in time.
    pub async fn route_on_screen(
        &self,
        app: &AppHandle,
        window: &WebviewWindow,
        tool_id: NetworkId,
    ) -> Option<String> {
        let asked = self.last_asked.fetch_add(1, Ordering::Relaxed);
        let (answer, answered) = oneshot::channel();
        self.waiting_now().insert(asked, answer);
        let target = EventTarget::webview_window(window.label());
        let route = match (WhereInToolAsked { asked, tool_id }).emit_to(app, target) {
            Ok(()) => tokio::time::timeout(ANSWERED_WITHIN, answered)
                .await
                .ok()
                .and_then(Result::ok)
                .flatten(),
            Err(_) => None,
        };
        self.waiting_now().remove(&asked);
        route
    }

    pub fn answer(&self, asked: u32, route: Option<String>) {
        if let Some(answer) = self.waiting_now().remove(&asked) {
            let _ = answer.send(route);
        }
    }

    fn waiting_now(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<u32, oneshot::Sender<Option<String>>>> {
        self.waiting
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

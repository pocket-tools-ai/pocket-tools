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

/// Only a page of the tool the person can see answers: past this, nobody
/// is looking at the tool, and the notification shows.
const ANSWER_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct RouteOnScreenRequests {
    last_request_id: AtomicU32,
    waiting: Mutex<HashMap<u32, oneshot::Sender<String>>>,
}

/// The window is asked where in `tool_id` the person is, and answers with
/// `answer_route_on_screen` and the same `request_id`.
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct RouteOnScreenRequested {
    pub request_id: u32,
    pub tool_id: NetworkId,
}

impl RouteOnScreenRequests {
    /// The route of `tool_id` that `window` has on screen, or none if no
    /// page of it on screen answers in time.
    pub async fn route_on_screen(
        &self,
        app: &AppHandle,
        window: &WebviewWindow,
        tool_id: NetworkId,
    ) -> Option<String> {
        let request_id = self.last_request_id.fetch_add(1, Ordering::Relaxed);
        let (answer, answered) = oneshot::channel();
        self.lock_waiting().insert(request_id, answer);
        let target = EventTarget::webview_window(window.label());
        let route = match (RouteOnScreenRequested {
            request_id,
            tool_id,
        })
        .emit_to(app, target)
        {
            Ok(()) => tokio::time::timeout(ANSWER_TIMEOUT, answered)
                .await
                .ok()
                .and_then(Result::ok),
            Err(_) => None,
        };
        self.lock_waiting().remove(&request_id);
        route
    }

    pub fn answer(&self, request_id: u32, route: String) {
        if let Some(answer) = self.lock_waiting().remove(&request_id) {
            let _ = answer.send(route);
        }
    }

    fn lock_waiting(&self) -> std::sync::MutexGuard<'_, HashMap<u32, oneshot::Sender<String>>> {
        self.waiting
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

//! What only the person can say in the middle of a bridged call, asked of
//! the window of the tool that calls: the call waits for their answer.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU32, Ordering},
    },
};

use futures::future::BoxFuture;
use serde::Serialize;
use tauri::{AppHandle, EventTarget, Manager, WebviewWindow, WindowEvent};
use tauri_specta::Event;
use tokio::sync::oneshot;

use crate::tools::{Person, PersonQuestion};

#[derive(Default)]
pub struct AskingPerson {
    last_asked: AtomicU32,
    waiting: Mutex<HashMap<u32, Waiting>>,
}

struct Waiting {
    window: String,
    answer: oneshot::Sender<bool>,
}

/// The window answers with `answer_person_question` and the same `asked`.
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct PersonAsked {
    pub asked: u32,
    pub question: PersonQuestion,
}

impl AskingPerson {
    pub fn answer(&self, asked: u32, yes: bool) {
        if let Some(waiting) = self.waiting().remove(&asked) {
            let _ = waiting.answer.send(yes);
        }
    }

    /// Nobody will answer in a window that is gone.
    fn window_closed(&self, window: &str) {
        self.waiting().retain(|_, waiting| waiting.window != window);
    }

    fn waiting(&self) -> MutexGuard<'_, HashMap<u32, Waiting>> {
        self.waiting
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The person, at the window showing the tool that calls.
struct PersonAt {
    app: AppHandle,
    window: String,
}

pub fn person_at(window: &WebviewWindow) -> Arc<dyn Person> {
    Arc::new(PersonAt {
        app: window.app_handle().clone(),
        window: window.label().to_string(),
    })
}

/// For every window: its questions go with it.
pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed) {
        window.state::<AskingPerson>().window_closed(window.label());
    }
}

impl Person for PersonAt {
    fn ask(&self, question: PersonQuestion) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            let asking = self.app.state::<AskingPerson>();
            let asked = asking.last_asked.fetch_add(1, Ordering::Relaxed);
            let (answer, answered) = oneshot::channel();
            let window = self.window.clone();
            asking.waiting().insert(asked, Waiting { window, answer });
            let at_window = EventTarget::webview_window(&self.window);
            if (PersonAsked { asked, question })
                .emit_to(&self.app, at_window)
                .is_err()
            {
                asking.answer(asked, false);
            }
            answered.await.unwrap_or(false)
        })
    }
}

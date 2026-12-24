//! What only the person can say in the middle of a bridged call, asked of
//! the window of the tool that calls: the call waits for their answer.

use std::sync::Arc;

use futures::future::BoxFuture;
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};

use crate::{
    asking_window::AskingWindow,
    tools::{Person, PersonQuestion},
};

/// Answered with whether they said yes.
#[derive(Default)]
pub struct AskingPerson(pub AskingWindow<bool>);

/// The window answers with `answer_person_question` and the same `asked`.
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct PersonAsked {
    pub asked: u32,
    pub question: PersonQuestion,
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

/// For every window: nobody will answer what was asked in one that is gone.
pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed) {
        let AskingPerson(asking) = &*window.state::<AskingPerson>();
        asking.window_closed(window.label());
    }
}

impl Person for PersonAt {
    fn ask(&self, question: PersonQuestion) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            let AskingPerson(asking) = &*self.app.state::<AskingPerson>();
            let asked = asking.ask(&self.app, &self.window, |asked| PersonAsked {
                asked,
                question,
            });
            asked.await.unwrap_or(false)
        })
    }
}

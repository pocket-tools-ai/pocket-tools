//! Bridged calls that wait for the person, each at the window of the tool
//! that calls.

use std::sync::Arc;

use futures::future::BoxFuture;
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};

use crate::{
    tools::{CallerWindow, PausedFor},
    window_requests::WindowRequests,
};

/// Each with whether it resumes, once the person decides.
#[derive(Default)]
pub struct PausedBridgedCalls(pub WindowRequests<bool>);

/// The window ends the pause with `resume_bridged_call` or
/// `cancel_bridged_call`.
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct BridgedCallPaused {
    pub call_id: u32,
    pub paused_for: PausedFor,
}

struct OpenWindow {
    app: AppHandle,
    label: String,
}

pub fn caller_window(window: &WebviewWindow) -> Arc<dyn CallerWindow> {
    Arc::new(OpenWindow {
        app: window.app_handle().clone(),
        label: window.label().to_string(),
    })
}

/// For every window: the calls paused at one that is gone don't resume.
pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed) {
        let PausedBridgedCalls(paused) = &*window.state::<PausedBridgedCalls>();
        paused.window_closed(window.label());
    }
}

impl CallerWindow for OpenWindow {
    fn pause_call(&self, paused_for: PausedFor) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            let PausedBridgedCalls(paused) = &*self.app.state::<PausedBridgedCalls>();
            let resumes = paused.ask(&self.app, &self.label, |call_id| BridgedCallPaused {
                call_id,
                paused_for,
            });
            resumes.await.unwrap_or(false)
        })
    }
}

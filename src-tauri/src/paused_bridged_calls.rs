//! Bridged calls that wait for the person, each at the screen of the tool
//! that calls.

use futures::future::BoxFuture;
use serde::Serialize;
use tauri::{Manager, WebviewWindow, WindowEvent};

use crate::{
    pending_questions::PendingQuestions,
    tools::{CallerScreen, PausedFor, ResumedWith},
};

#[derive(Default)]
pub struct PausedBridgedCalls(PendingQuestions<ResumedWith>);

impl PausedBridgedCalls {
    pub fn resume(&self, pause_id: u32, resumed_with: ResumedWith) {
        self.0.answer(pause_id, resumed_with);
    }
}

/// The interface ends the pause with `resume_bridged_call`.
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct BridgedCallPaused {
    pub pause_id: u32,
    pub paused_for: PausedFor,
}

/// For every window: nothing more is decided in one that is gone.
pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed) {
        let PausedBridgedCalls(paused) = &*window.state::<PausedBridgedCalls>();
        paused.window_closed(window.label());
    }
}

impl CallerScreen for WebviewWindow {
    fn pause_call(&self, paused_for: PausedFor) -> BoxFuture<'_, ResumedWith> {
        Box::pin(async move {
            let PausedBridgedCalls(paused) = &*self.state::<PausedBridgedCalls>();
            let resumed = paused.ask(self.app_handle(), self.label(), |pause_id| {
                BridgedCallPaused {
                    pause_id,
                    paused_for,
                }
            });
            resumed.await.unwrap_or(ResumedWith::NothingDecided)
        })
    }
}

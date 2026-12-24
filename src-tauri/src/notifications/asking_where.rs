//! Where in a tool the person is, asked of the window showing it as a
//! notification comes in: only the tool knows, and it tells only the page
//! that frames it.

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, WebviewWindow};
use tool::NetworkId;

use crate::pending_questions::PendingQuestions;

/// Only a page of the tool the person can see answers: past this, nobody
/// is looking at the tool, and the notification shows.
const ANSWERED_WITHIN: Duration = Duration::from_millis(500);

/// Answered with the route on screen.
#[derive(Default)]
pub struct AskingWhere(pub PendingQuestions<String>);

/// The window is asked where in `tool_id` the person is, and answers with
/// `here_in_tool` and the same `asked`.
#[derive(Serialize, Clone, specta::Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
pub struct WhereInToolAsked {
    pub asked: u32,
    pub tool_id: NetworkId,
}

impl AskingWhere {
    /// The route of `tool_id` that `window` has on screen, or none if no
    /// page of it on screen answers in time.
    pub async fn route_on_screen(
        &self,
        app: &AppHandle,
        window: &WebviewWindow,
        tool_id: NetworkId,
    ) -> Option<String> {
        let AskingWhere(asking) = self;
        let asked = asking.ask(app, window.label(), |asked| WhereInToolAsked {
            asked,
            tool_id,
        });
        tokio::time::timeout(ANSWERED_WITHIN, asked).await.ok()?
    }
}

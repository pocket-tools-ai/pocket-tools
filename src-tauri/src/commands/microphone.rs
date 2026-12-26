//! What the person says of a tool using the microphone: see
//! `docs/microphone.md`.

use tauri::{State, Webview, Wry};
use tool::NetworkId;
use tools_runtime::{Permission, ToolsRuntime};

use super::{CommandError, run_and_report_changed_tools};
use crate::{changed::WithWhatChanged, microphone::ExpectedMicrophoneRequests};

#[tauri::command]
#[specta::specta]
pub async fn set_microphone_permission(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
    permission: Permission,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(&tools, tools.set_microphone_permission(tool_id, permission)).await
}

/// Lets this window's next request for the microphone through.
#[tauri::command]
#[specta::specta]
pub fn expect_microphone_request(
    webview: Webview<Wry>,
    expected: State<'_, ExpectedMicrophoneRequests>,
) {
    expected.expect_one(webview.label());
}

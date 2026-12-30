//! See `docs/http-requests.md`.

use tauri::State;
use tool::{HttpRequestDomain, ToolId};
use tools_runtime::ToolsRuntime;

use super::{CommandError, run_and_report_changed_tools};
use crate::changed::WithWhatChanged;

#[tauri::command]
#[specta::specta]
pub async fn set_http_request_domain_permissions(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    granted: Vec<HttpRequestDomain>,
    denied: Vec<HttpRequestDomain>,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(
        &tools,
        Box::pin(tools.set_http_request_domain_permissions(tool_id, granted, denied)),
    )
    .await
}

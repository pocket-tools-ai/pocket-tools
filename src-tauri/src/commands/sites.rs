//! See `docs/sites.md`.

use tauri::State;
use tool::{Site, ToolId};
use tools_runtime::{Permission, ToolsRuntime};

use super::{CommandError, run_and_report_changed_tools};
use crate::changed::WithWhatChanged;

#[tauri::command]
#[specta::specta]
pub async fn set_sites_permission(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    sites: Vec<Site>,
    permission: Permission,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(
        &tools,
        Box::pin(tools.set_sites_permission(tool_id, sites, permission)),
    )
    .await
}

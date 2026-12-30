//! See `docs/external-domains.md`.

use tauri::State;
use tool::{ExternalDomain, ToolId};
use tools_runtime::{Permission, ToolsRuntime};

use super::{CommandError, run_and_report_changed_tools};
use crate::changed::WithWhatChanged;

#[tauri::command]
#[specta::specta]
pub async fn set_external_domain_permission(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    domain: ExternalDomain,
    permission: Permission,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(
        &tools,
        Box::pin(tools.set_external_domain_permission(tool_id, domain, permission)),
    )
    .await
}

/// As a data URL.
#[tauri::command]
#[specta::specta]
pub async fn external_domain_icon(
    tools: State<'_, ToolsRuntime>,
    domain: ExternalDomain,
) -> Result<Option<String>, CommandError> {
    let icon = Box::pin(tools.external_domain_icon(&domain)).await;
    Ok(icon.map(|icon| icon.data_url()))
}

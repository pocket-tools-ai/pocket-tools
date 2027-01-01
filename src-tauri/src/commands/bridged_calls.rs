//! See `docs/bridged-calls.md`.

use tauri::State;
use tool::{DefinitionHash, ToolId};

use super::{CommandError, run_and_report_changed_tools};
use crate::changed::WithWhatChanged;
use tools_runtime::{BridgedCallPermissions, ToolsRuntime};

#[tauri::command]
#[specta::specta]
pub async fn get_bridged_call_permissions(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<Vec<BridgedCallPermissions>, CommandError> {
    Ok(tools.bridged_call_permissions(tool_id).await?)
}

/// Of a tool in neither list nothing is decided.
#[tauri::command]
#[specta::specta]
pub async fn set_bridged_call_permissions(
    tools: State<'_, ToolsRuntime>,
    caller: ToolId,
    definition_hash: DefinitionHash,
    granted: Vec<ToolId>,
    denied: Vec<ToolId>,
) -> Result<WithWhatChanged<()>, CommandError> {
    let setting = tools.set_bridged_call_permissions(caller, definition_hash, granted, denied);
    run_and_report_changed_tools(&tools, Box::pin(setting)).await
}

#[tauri::command]
#[specta::specta]
pub async fn set_preferred_bridged_call_target(
    tools: State<'_, ToolsRuntime>,
    caller: ToolId,
    definition_hash: DefinitionHash,
    target: ToolId,
) -> Result<WithWhatChanged<()>, CommandError> {
    let setting = tools.set_preferred_bridged_call_target(caller, definition_hash, target);
    run_and_report_changed_tools(&tools, Box::pin(setting)).await
}

//! What the person says of the calls between their tools: see
//! `docs/bridged-calls.md`. The calls come through `tool_call`.

use tauri::State;
use tool::{FunctionHash, NetworkId};

use super::{CommandError, run_and_report_changed_tools};
use crate::changed::WithWhatChanged;
use tools_runtime::{BridgedCallPermissions, ToolsRuntime};

/// For each external function of the tool of which the person has decided
/// something.
#[tauri::command]
#[specta::specta]
pub async fn get_bridged_call_permissions(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
) -> Result<Vec<BridgedCallPermissions>, CommandError> {
    Ok(tools.bridged_call_permissions(tool_id).await?)
}

/// Keeps which tools the person lets answer the function, and which not. Of
/// any other nothing is decided.
#[tauri::command]
#[specta::specta]
pub async fn set_bridged_call_permissions(
    tools: State<'_, ToolsRuntime>,
    caller: NetworkId,
    function_hash: FunctionHash,
    granted: Vec<NetworkId>,
    denied: Vec<NetworkId>,
) -> Result<WithWhatChanged<()>, CommandError> {
    let setting = tools.set_bridged_call_permissions(caller, function_hash, granted, denied);
    run_and_report_changed_tools(&tools, setting).await
}

/// Keeps which of the tools granted answers when only one should.
#[tauri::command]
#[specta::specta]
pub async fn set_preferred_bridged_call_target(
    tools: State<'_, ToolsRuntime>,
    caller: NetworkId,
    function_hash: FunctionHash,
    target: NetworkId,
) -> Result<WithWhatChanged<()>, CommandError> {
    let setting = tools.set_preferred_bridged_call_target(caller, function_hash, target);
    run_and_report_changed_tools(&tools, setting).await
}

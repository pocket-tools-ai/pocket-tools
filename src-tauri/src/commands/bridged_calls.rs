//! What the person says of the calls between their tools: see
//! `docs/bridged-calls.md`. The calls come through `tool_call`.

use tauri::State;
use tool::{FunctionHash, NetworkId};

use super::{CommandError, changing_tools};
use crate::changed::Mutated;
use tools_runtime::{BridgedCallPermissions, PermissionsDecision, ToolsRuntime};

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

/// Keeps what the person decided of the targets they were shown.
#[tauri::command]
#[specta::specta]
pub async fn set_bridged_call_permissions(
    tools: State<'_, ToolsRuntime>,
    caller: NetworkId,
    function_hash: FunctionHash,
    shown: Vec<NetworkId>,
    decision: PermissionsDecision,
) -> Result<Mutated<()>, CommandError> {
    let setting = tools.set_bridged_call_permissions(caller, function_hash, shown, decision);
    changing_tools(&tools, setting).await
}

//! What the person says of the calls between their tools: see
//! `docs/bridged-calls.md`. The calls come through `tool_call`.

use tauri::State;
use tool::{DefinitionHash, NetworkId};

use super::{CommandError, changing_tools};
use crate::{
    changed::Mutated,
    paused_bridged_calls::PausedBridgedCalls,
    tools::{BridgedCallPermissions, PermissionsDecision, ResumedWith, Tools},
};

/// Ends the pause that `BridgedCallPaused` told of.
#[tauri::command]
#[specta::specta]
pub fn resume_bridged_call(
    paused: State<'_, PausedBridgedCalls>,
    pause_id: u32,
    resumed_with: ResumedWith,
) {
    paused.resume(pause_id, resumed_with);
}

/// For each definition the tool consumes of which the person has decided
/// something.
#[tauri::command]
#[specta::specta]
pub async fn get_bridged_call_permissions(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<Vec<BridgedCallPermissions>, CommandError> {
    Ok(tools.bridged_call_permissions(tool_id).await?)
}

/// Keeps what the person decided of the targets they were shown.
#[tauri::command]
#[specta::specta]
pub async fn set_bridged_call_permissions(
    tools: State<'_, Tools>,
    caller: NetworkId,
    definition: DefinitionHash,
    shown: Vec<NetworkId>,
    decision: PermissionsDecision,
) -> Result<Mutated<()>, CommandError> {
    let setting = tools.set_bridged_call_permissions(caller, definition, shown, decision);
    changing_tools(&tools, setting).await
}

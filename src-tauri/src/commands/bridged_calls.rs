//! What the person says of the calls between their tools: see
//! `docs/bridged-calls.md`. The calls come through `tool_call`.

use tauri::State;
use tool::{DefinitionHash, NetworkId};

use super::{CommandError, changing_tools};
use crate::{
    changed::Mutated,
    paused_bridged_calls::PausedBridgedCalls,
    tools::{BridgedCallPermissions, Tools},
};

/// The person decided what the call was paused for: it goes on.
#[tauri::command]
#[specta::specta]
pub fn resume_bridged_call(paused: State<'_, PausedBridgedCalls>, call_id: u32) {
    paused.0.answer(call_id, true);
}

/// The person closed what the call was paused for without deciding.
#[tauri::command]
#[specta::specta]
pub fn cancel_bridged_call(paused: State<'_, PausedBridgedCalls>, call_id: u32) {
    paused.0.answer(call_id, false);
}

/// Who answers each definition the tool consumes, as far as the person has
/// decided it.
#[tauri::command]
#[specta::specta]
pub async fn get_bridged_call_permissions(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<Vec<BridgedCallPermissions>, CommandError> {
    Ok(tools.bridged_call_permissions(tool_id).await?)
}

#[tauri::command]
#[specta::specta]
pub async fn set_bridged_call_permissions(
    tools: State<'_, Tools>,
    caller: NetworkId,
    definition: DefinitionHash,
    only_one: bool,
    chosen: Vec<NetworkId>,
    not_chosen: Vec<NetworkId>,
) -> Result<Mutated<()>, CommandError> {
    let setting =
        tools.set_bridged_call_permissions(caller, definition, only_one, chosen, not_chosen);
    changing_tools(&tools, setting).await
}

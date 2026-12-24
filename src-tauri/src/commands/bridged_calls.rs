//! What the person says of the calls between their tools: see
//! `docs/bridged-calls.md`. The calls come through `tool_call`.

use tauri::State;
use tool::{DefinitionHash, NetworkId};

use super::{CommandError, changing_tools};
use crate::{
    asking_person::AskingPerson,
    changed::Mutated,
    tools::{TargetChoice, Tools},
};

/// Answers `PersonAsked`.
#[tauri::command]
#[specta::specta]
pub fn answer_person_question(asking: State<'_, AskingPerson>, asked: u32, yes: bool) {
    asking.0.answer(asked, yes);
}

/// Who answers each definition the tool consumes, as far as the person has
/// decided it.
#[tauri::command]
#[specta::specta]
pub async fn tool_target_choices(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<Vec<TargetChoice>, CommandError> {
    Ok(tools.target_choices(tool_id).await?)
}

#[tauri::command]
#[specta::specta]
pub async fn set_bridged_call_targets(
    tools: State<'_, Tools>,
    caller: NetworkId,
    definition: DefinitionHash,
    only_one: bool,
    chosen: Vec<NetworkId>,
    not_chosen: Vec<NetworkId>,
) -> Result<Mutated<()>, CommandError> {
    let setting = tools.set_bridged_call_targets(caller, definition, only_one, chosen, not_chosen);
    changing_tools(&tools, setting).await
}

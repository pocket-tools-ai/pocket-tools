//! Calls from a tool on show to the person's other tools, and what the
//! person says of them: see `docs/bridged-calls.md`.

use std::sync::Arc;

use serde_json::Value;
use tauri::{State, WebviewWindow};
use tool::{DefinitionHash, NetworkId};

use super::{CommandError, changing_tools, data::Target};
use crate::{
    asking_person::{AskingPerson, person_at},
    changed::Mutated,
    editors::{Editors, OfDraft},
    tools::{Caller, Person, TargetChoice, Tools},
};

/// `callOne` of the tool API.
#[tauri::command]
#[specta::specta]
pub async fn call_one_tool(
    window: WebviewWindow,
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    target: Target,
    name: String,
    input: Value,
) -> Result<Value, CommandError> {
    let caller = caller(&tools, &editors, &target, person_at(&window)).await?;
    let answered = caller.call_one(&name, &input).await;
    answered.map_err(|why| why.as_str().into())
}

/// `callAll` of the tool API.
#[tauri::command]
#[specta::specta]
pub async fn call_all_tools(
    window: WebviewWindow,
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    target: Target,
    name: String,
    input: Value,
) -> Result<Value, CommandError> {
    let caller = caller(&tools, &editors, &target, person_at(&window)).await?;
    let answered = caller.call_all(&name, &input).await;
    answered.map_err(|why| why.as_str().into())
}

async fn caller(
    tools: &Tools,
    editors: &Editors,
    target: &Target,
    person: Arc<dyn Person>,
) -> Result<Caller, CommandError> {
    Ok(match target {
        Target::Tool(tool_id) => {
            // Only one that is open calls.
            tools.node(*tool_id).await?;
            Caller::page(tools, tools.get(*tool_id).await?, person)
        }
        Target::Editor(editor_id) => {
            let shown = OfDraft::Shown;
            editors
                .caller(tools, editor_id, shown, Some(person))
                .await?
        }
        // A check renders it with nobody looking.
        Target::Render(editor_id) => {
            let rendered = OfDraft::Rendered;
            editors.caller(tools, editor_id, rendered, None).await?
        }
    })
}

/// Answers `PersonAsked`.
#[tauri::command]
#[specta::specta]
pub fn answer_person_question(asking: State<'_, AskingPerson>, asked: u32, yes: bool) {
    asking.answer(asked, yes);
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

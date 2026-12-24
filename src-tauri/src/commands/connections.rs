//! What a tool on show asks of the person's other tools, and who the
//! person lets answer: see `docs/connections.md`.

use std::collections::HashMap;

use serde_json::Value;
use tauri::State;
use tool::NetworkId;
use tool_node::Writes;

use super::{CommandError, changing_tools, data::Target};
use crate::{
    app_node::{Answerers, HowMany, Question},
    changed::Mutated,
    editors::{Editors, OfDraft},
    tools::{CallOutcome, CallingTool, Choice, Tools},
};

/// `callOne` and `callAll` of the tool API. `confirmed` once the person
/// agreed to a `ConfirmationNeeded`: the interface says it, never the tool.
#[tauri::command]
#[specta::specta]
pub async fn call_other_tools(
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    target: Target,
    how_many: HowMany,
    name: String,
    input: Value,
    confirmed: bool,
) -> Result<CallOutcome, CommandError> {
    let calling = match &target {
        Target::Tool(tool_id) => {
            // Only one that is open asks.
            tools.node(*tool_id).await?;
            CallingTool {
                tool: tools.get(*tool_id).await?,
                drafts: HashMap::new(),
                writes: Writes::Published,
            }
        }
        Target::Editor(editor_id) => editors.calling_tool(editor_id, OfDraft::Shown).await?,
        Target::Render(editor_id) => editors.calling_tool(editor_id, OfDraft::Rendered).await?,
    };
    let answering = tools.call_other_tools(&calling, how_many, &name, &input, confirmed);
    Ok(answering.await?)
}

/// Who answers each thing the tool asked of others, as far as the person
/// decided it.
#[tauri::command]
#[specta::specta]
pub async fn tool_choices(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<Vec<Choice>, CommandError> {
    Ok(tools.choices(tool_id).await?)
}

#[tauri::command]
#[specta::specta]
pub async fn set_answerers(
    tools: State<'_, Tools>,
    question: Question,
    answerers: Answerers,
) -> Result<Mutated<()>, CommandError> {
    changing_tools(&tools, tools.set_answerers(question, answerers)).await
}

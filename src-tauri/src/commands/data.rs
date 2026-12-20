//! What a tool on show asks for through the tool API, answered from the
//! tool's network or, for a tool editor's draft, from the editor's stand-in
//! backend. Which calls there are is `tool_store::api`'s to say.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CommandError;
use tool::{NetworkId, api::NewOperations};
use tool_editor::Answered;
use tool_node::{EphemeralMessage, NodeEvent, TopicId};
use tool_store::{Call, StoreEvent};

use crate::{
    editors::{Editors, OfDraft},
    tools::Tools,
};

/// Whose calls these are: those of an open tool, of the draft on show in a
/// tool editor, or of the page a tool editor's check renders.
#[derive(Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    Tool(NetworkId),
    Editor(String),
    Render(String),
}

/// Starts the tool's network; it runs until the tool is closed. Answers the
/// bundle it runs then: opening moves it to its author's newest version
/// first, whose files show instead of those that may have begun to.
#[tauri::command]
#[specta::specta]
pub async fn open_tool(
    tools: State<'_, Tools>,
    tool_id: NetworkId,
) -> Result<tool::BundleHash, CommandError> {
    let node = tools.open(tool_id).await?;
    Ok(node.tool().bundle().hash())
}

#[tauri::command]
#[specta::specta]
pub async fn close_tool(tools: State<'_, Tools>, tool_id: NetworkId) -> Result<(), CommandError> {
    tools.close(tool_id).await;
    Ok(())
}

/// A call through the tool API: a method's name and its arguments, as the
/// tool made it.
#[tauri::command]
#[specta::specta]
pub async fn tool_call(
    app: AppHandle,
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    target: Target,
    method: String,
    args: Vec<Value>,
) -> Result<Value, CommandError> {
    let call = Call::parse(&method, &args).map_err(|why| CommandError::from(why.as_str()))?;
    let (editor_id, stand_in) = match &target {
        Target::Tool(tool_id) => return Ok(tools.node(*tool_id).await?.answer(call).await?),
        Target::Editor(editor_id) => (editor_id, OfDraft::Shown),
        Target::Render(editor_id) => (editor_id, OfDraft::Rendered),
    };
    // Nobody else is in an editor's stand-in backend: what a tool's network
    // tells as it arrives is told here when the draft itself changes it.
    let Answered { value, events } = editors.answer(editor_id, stand_in, call).await?;
    for event in events {
        emit_heard(&app, &target, event);
    }
    Ok(value)
}

/// What the UI hears when a log of a tool on show has new operations.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "new-operations")]
pub struct NewOperationsEvent {
    target: Target,
    #[serde(flatten)]
    new: NewOperations,
}

/// What the UI hears when the members of a private topic of a tool on show
/// change.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "members-changed")]
pub struct MembersChangedEvent {
    target: Target,
    topic_id: TopicId,
}

/// What the UI hears for each short-lived message an open tool receives.
/// A draft in the tool editor receives none: nobody else is there.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "ephemeral-message")]
pub struct EphemeralEvent {
    target: Target,
    message: EphemeralMessage,
}

/// Tells the UI what the network of an open tool, or an editor's stand-in
/// backend, says, if a tool on show hears of it.
pub fn emit_heard(app: &AppHandle, target: &Target, event: NodeEvent) {
    let target = target.clone();
    let _ = match event {
        NodeEvent::Store(StoreEvent::LogGrew(new)) => NewOperationsEvent { target, new }.emit(app),
        NodeEvent::MembersChanged(topic_id) => MembersChangedEvent { target, topic_id }.emit(app),
        NodeEvent::EphemeralHeard(message) => EphemeralEvent { target, message }.emit(app),
        // A tool hears of an operation once it is valid, and of its
        // versions never: the UI reads the change requests as a live list.
        NodeEvent::Store(
            StoreEvent::OperationTakenIn
            | StoreEvent::VersionPublished(_)
            | StoreEvent::ChangeRequested(_)
            | StoreEvent::ChangeRequestDeclined { .. },
        ) => Ok(()),
    };
}

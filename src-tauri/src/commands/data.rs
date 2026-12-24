//! What a tool on show asks for through the tool API, answered from the
//! tool's network or, for a tool editor's draft, from the editor's stand-in
//! backend. Which calls there are is `tool::api`'s to say.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_specta::Event;

use super::CommandError;
use tool::{
    NetworkId,
    api::{Call, NewOperations, OtherToolsCall},
};
use tool_editor::Answered;
use tool_node::{EphemeralMessage, NodeEvent, TopicId};
use tool_store::StoreEvent;

use crate::{
    editors::{Editors, OfDraft},
    paused_bridged_calls::caller_window,
    tools::{Caller, Tools},
};

/// Where a call comes from: those of an open tool, of the draft on show in a
/// tool editor, or of the page a tool editor's check renders.
#[derive(Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CallOrigin {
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
    window: WebviewWindow,
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    origin: CallOrigin,
    method: String,
    args: Vec<Value>,
) -> Result<Value, CommandError> {
    if let Some(call) = OtherToolsCall::parse(&method, &args) {
        let call = call.map_err(|why| CommandError::from(why.as_str()))?;
        let (editor_id, stand_in) = match &origin {
            CallOrigin::Tool(tool_id) => {
                // Only one that is open calls.
                tools.node(*tool_id).await?;
                let tool = tools.get(*tool_id).await?;
                let caller = Caller::page(&tools, tool, caller_window(&window));
                return caller.call(call).await.map_err(|why| why.as_str().into());
            }
            CallOrigin::Editor(editor_id) => (editor_id, OfDraft::Shown),
            CallOrigin::Render(editor_id) => (editor_id, OfDraft::Rendered),
        };
        return Ok(editors
            .answer_other_tools(editor_id, stand_in, &call)
            .await?);
    }
    let call = Call::parse(&method, &args).map_err(|why| CommandError::from(why.as_str()))?;
    let (editor_id, stand_in) = match &origin {
        CallOrigin::Tool(tool_id) => return Ok(tools.node(*tool_id).await?.answer(call).await?),
        CallOrigin::Editor(editor_id) => (editor_id, OfDraft::Shown),
        CallOrigin::Render(editor_id) => (editor_id, OfDraft::Rendered),
    };
    // Nobody else is in an editor's stand-in backend: what a tool's network
    // tells as it arrives is told here when the draft itself changes it.
    let Answered { value, events } = editors.answer(editor_id, stand_in, call).await?;
    for event in events {
        emit_heard(&app, &origin, event);
    }
    Ok(value)
}

/// What the UI hears when a log of a tool on show has new operations.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "new-operations")]
pub struct NewOperationsEvent {
    origin: CallOrigin,
    #[serde(flatten)]
    new: NewOperations,
}

/// What the UI hears when the members of a private topic of a tool on show
/// change.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "members-changed")]
pub struct MembersChangedEvent {
    origin: CallOrigin,
    topic_id: TopicId,
}

/// What the UI hears for each short-lived message an open tool receives.
/// A draft in the tool editor receives none: nobody else is there.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "ephemeral-message")]
pub struct EphemeralEvent {
    origin: CallOrigin,
    message: EphemeralMessage,
}

/// Tells the UI what the network of an open tool, or an editor's stand-in
/// backend, says, if a tool on show hears of it.
pub fn emit_heard(app: &AppHandle, origin: &CallOrigin, event: NodeEvent) {
    let origin = origin.clone();
    let _ = match event {
        NodeEvent::Store(StoreEvent::LogGrew(new)) => NewOperationsEvent { origin, new }.emit(app),
        NodeEvent::MembersChanged(topic_id) => MembersChangedEvent { origin, topic_id }.emit(app),
        NodeEvent::EphemeralHeard(message) => EphemeralEvent { origin, message }.emit(app),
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

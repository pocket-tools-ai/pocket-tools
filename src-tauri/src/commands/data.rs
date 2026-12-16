//! What a tool on show asks for through the tool API, answered from the
//! tool's network or, for a tool editor's draft, from the editor's stand-in
//! backend. Which calls there are is `tool_store::api`'s to say.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CommandError;
use tool::{
    NetworkId,
    api::{NewOperations, TopicLog},
};
use tool_node::{EphemeralMessage, NodeEvent, TopicId};
use tool_store::{Call, HostCall, StoreCall, StoreEvent};

use crate::{
    editors::{Editors, OfDraft},
    tools::{HeardFromTool, Tools},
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

/// Starts the tool's network; it runs until the tool is closed.
#[tauri::command]
#[specta::specta]
pub async fn open_tool(tools: State<'_, Tools>, tool_id: NetworkId) -> Result<(), CommandError> {
    tools.open(tool_id).await?;
    Ok(())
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
    let changes = match &call {
        Call::Host(HostCall::CreateOperation { topic_id, .. }) => Some((*topic_id, Changed::Logs)),
        Call::Host(
            HostCall::AddMember { topic_id, .. } | HostCall::RemoveMember { topic_id, .. },
        ) => Some((*topic_id, Changed::Members)),
        _ => None,
    };
    let answer = editors.answer(editor_id, stand_in, call).await?;
    match changes {
        Some((topic_id, Changed::Logs)) => {
            let logs = Call::Store(StoreCall::AllLogsForTopic { topic_id });
            let logs = editors.answer(editor_id, stand_in, logs).await;
            announce_each_log(&app, &target, topic_id, logs.unwrap_or_default());
        }
        Some((topic_id, Changed::Members)) => {
            emit_members_changed(&app, &target, topic_id);
        }
        None => {}
    }
    Ok(answer)
}

/// What a call of a draft changes in the topic it names.
enum Changed {
    Logs,
    Members,
}

/// Tells each log of the topic the draft just wrote in, with its length now.
fn announce_each_log(app: &AppHandle, target: &Target, topic_id: TopicId, logs: Value) {
    let Ok(logs) = serde_json::from_value::<Vec<TopicLog>>(logs) else {
        return;
    };
    for log in logs {
        let new = NewOperations {
            topic_id,
            log_id: log.log_id,
            author: log.author,
            length: log.length,
        };
        emit_new_operations(app, target, &new);
    }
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

fn emit_new_operations(app: &AppHandle, target: &Target, new: &NewOperations) {
    let heard = NewOperationsEvent {
        target: target.clone(),
        new: new.clone(),
    };
    let _ = heard.emit(app);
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

fn emit_members_changed(app: &AppHandle, target: &Target, topic_id: TopicId) {
    let heard = MembersChangedEvent {
        target: target.clone(),
        topic_id,
    };
    let _ = heard.emit(app);
}

/// What the UI hears for each short-lived message an open tool receives.
/// A draft in the tool editor receives none: nobody else is there.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "ephemeral-message")]
pub struct EphemeralEvent {
    tool_id: NetworkId,
    message: EphemeralMessage,
}

/// Tells the UI what the network of an open tool says, if a tool on show
/// hears of it.
pub fn emit_heard_from_tool(app: &AppHandle, heard: HeardFromTool) {
    let HeardFromTool { tool_id, event } = heard;
    let target = Target::Tool(tool_id);
    match event {
        NodeEvent::Store(StoreEvent::LogGrew(new)) => emit_new_operations(app, &target, &new),
        NodeEvent::MembersChanged(topic_id) => emit_members_changed(app, &target, topic_id),
        NodeEvent::EphemeralHeard(message) => {
            let _ = EphemeralEvent { tool_id, message }.emit(app);
        }
        // A tool hears of an operation once it is valid, and of its
        // versions never: the UI reads the change requests as a live list.
        NodeEvent::Store(
            StoreEvent::OperationTakenIn
            | StoreEvent::VersionPublished(_)
            | StoreEvent::ChangeRequested(_)
            | StoreEvent::ChangeRequestDeclined { .. },
        ) => {}
    }
}

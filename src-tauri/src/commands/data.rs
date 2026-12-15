//! What a tool on show asks for through the tool API, answered from the
//! tool's network or, for a tool editor's draft, from the editor's stand-in
//! backend. Which calls there are is `tool::api`'s to say.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};

use super::CommandError;
use tool::api::{self, NewOperations, TopicLog};
use tool_node::EphemeralMessage;

use crate::{
    editors::{Editors, StandIn},
    tools::Tools,
};

/// Whose calls these are: those of an open tool, of the draft on show in a
/// tool editor, or of the page a tool editor's check renders.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    Tool(String),
    Editor(String),
    Render(String),
}

/// Starts the tool's network; it runs until the tool is closed.
#[tauri::command]
pub async fn open_tool(tools: State<'_, Tools>, tool_id: String) -> Result<(), CommandError> {
    tools.open(&tool_id).await?;
    Ok(())
}

#[tauri::command]
pub async fn close_tool(tools: State<'_, Tools>, tool_id: String) -> Result<(), CommandError> {
    tools.close(&tool_id).await;
    Ok(())
}

/// A call through the tool API: a method's name and its arguments, as the
/// tool made it.
#[tauri::command]
pub async fn tool_call(
    app: AppHandle,
    tools: State<'_, Tools>,
    editors: State<'_, Editors>,
    target: Target,
    method: String,
    args: Vec<Value>,
) -> Result<Value, CommandError> {
    let (editor_id, stand_in) = match &target {
        Target::Tool(tool_id) => {
            let node = tools.node(tool_id).await?;
            return Ok(api::call(&mut &*node, &method, &args).await?);
        }
        Target::Editor(editor_id) => (editor_id, StandIn::Shown),
        Target::Render(editor_id) => (editor_id, StandIn::Rendered),
    };
    let answer = editors.call(editor_id, stand_in, &method, &args).await?;
    // Nobody else is in an editor's stand-in backend: what a tool's network
    // tells as it arrives is told here when the draft itself changes it.
    match (method.as_str(), args.first().and_then(Value::as_str)) {
        ("createOperation", Some(_)) => {
            announce_written_in_editor(&app, &editors, &target, editor_id, stand_in, &args).await;
        }
        ("addMember" | "removeMember", Some(topic)) => emit_members_changed(&app, &target, topic),
        _ => {}
    }
    Ok(answer)
}

/// Tells each log of the topic the draft just wrote in, with its length now.
async fn announce_written_in_editor(
    app: &AppHandle,
    editors: &Editors,
    target: &Target,
    editor_id: &str,
    stand_in: StandIn,
    create_operation_args: &[Value],
) {
    let Some(topic) = create_operation_args.first() else {
        return;
    };
    let logs = editors
        .call(
            editor_id,
            stand_in,
            "allLogsForTopic",
            std::slice::from_ref(topic),
        )
        .await;
    let Ok(Ok(logs)) = logs.map(serde_json::from_value::<Vec<TopicLog>>) else {
        return;
    };
    for log in logs {
        let new = NewOperations {
            topic_id: topic.as_str().unwrap_or_default().to_string(),
            log_id: log.log_id,
            author: log.author,
            length: log.length,
        };
        emit_new_operations(app, target, &new);
    }
}

/// What the UI hears when a log of a tool on show has new operations.
pub const NEW_OPERATIONS_EVENT: &str = "new-operations";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct NewOperationsEvent<'a> {
    target: &'a Target,
    #[serde(flatten)]
    new: &'a NewOperations,
}

pub fn emit_new_operations(app: &AppHandle, target: &Target, new: &NewOperations) {
    let _ = app.emit(NEW_OPERATIONS_EVENT, NewOperationsEvent { target, new });
}

/// What the UI hears when the members of a private topic of a tool on show
/// change.
pub const MEMBERS_CHANGED_EVENT: &str = "members-changed";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MembersChangedEvent<'a> {
    target: &'a Target,
    topic_id: &'a str,
}

pub fn emit_members_changed(app: &AppHandle, target: &Target, topic_id: &str) {
    let _ = app.emit(
        MEMBERS_CHANGED_EVENT,
        MembersChangedEvent { target, topic_id },
    );
}

/// What the UI hears for each short-lived message an open tool receives.
/// A draft in the tool editor receives none: nobody else is there.
pub const EPHEMERAL_EVENT: &str = "ephemeral-message";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct EphemeralEvent<'a> {
    tool_id: &'a str,
    message: &'a EphemeralMessage,
}

pub fn emit_ephemeral(app: &AppHandle, tool_id: &str, message: &EphemeralMessage) {
    let _ = app.emit(EPHEMERAL_EVENT, EphemeralEvent { tool_id, message });
}

//! What a tool on show asks for through the tool API, answered from the
//! tool's network or, for a tool editor's draft, from the editor's simulated
//! backend. Which calls there are is `tool::api`'s to say.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CommandError;
use tool::{
    NetworkId,
    api::{ApiCall, NewOperations},
};
use tool_editor::AnswerWithEvents;
use tool_node::{EphemeralMessage, NodeEvent, TopicId};
use tool_store::StoreEvent;

use crate::editors::{DraftBackend, Editors};
use tools_runtime::{
    AllowedForNow, BridgedCallError, CallingTool, DecisionNeeded, ToolsRuntime, UndecidedCall,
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

/// Starts the tool's network, which runs until the tool is closed, and moves
/// the tool to its author's newest version. Answers the bundle it runs then,
/// whose files show instead of those that may have begun to.
#[tauri::command]
#[specta::specta]
pub async fn open_tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
) -> Result<tool::BundleHash, CommandError> {
    // Open first, so that its network does not close in between only to open
    // again.
    tools.open(tool_id).await?;
    tools.move_to_newest_version(tool_id).await?;
    let node = tools.node(tool_id).await?;
    Ok(node.tool().bundle().hash())
}

#[tauri::command]
#[specta::specta]
pub async fn close_tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: NetworkId,
) -> Result<(), CommandError> {
    tools.close(tool_id).await;
    Ok(())
}

/// What a call through the tool API comes to.
#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ToolCallAnswer {
    Value(Value),
    /// Nothing was done: once the person decides, the call is made again.
    DecisionNeeded(Box<DecisionNeeded>),
}

/// A call through the tool API: a method's name and its arguments, as the
/// tool made it. The last three are what the person said of calls to other
/// tools, which the interface keeps while the tool is open.
#[tauri::command]
#[specta::specta]
#[expect(clippy::too_many_arguments, reason = "the interface names each")]
pub async fn tool_call(
    app: AppHandle,
    tools: State<'_, ToolsRuntime>,
    editors: State<'_, Editors>,
    origin: CallOrigin,
    method: String,
    args: Vec<Value>,
    left_undecided: Vec<UndecidedCall>,
    allowed_for_now: Vec<AllowedForNow>,
    confirmed_target: Option<NetworkId>,
) -> Result<ToolCallAnswer, CommandError> {
    let call = ApiCall::parse(&method, &args).map_err(|why| CommandError::from(why.as_str()))?;
    let (editor_id, draft_backend) = match &origin {
        CallOrigin::Tool(tool_id) => {
            // Only one that is open calls.
            let node = tools.node(*tool_id).await?;
            let call = match call {
                ApiCall::ToNode(call) => {
                    return Ok(ToolCallAnswer::Value(node.answer(call).await?));
                }
                ApiCall::ToOtherTools(call) => call,
            };
            let tool = tools.get(*tool_id).await?;
            let calling_tool = CallingTool::from_page(
                &tools,
                tool,
                left_undecided,
                allowed_for_now,
                confirmed_target,
            );
            return match calling_tool.call(call).await {
                Ok(value) => Ok(ToolCallAnswer::Value(value)),
                // The other tool, its network or its code: never what the
                // calling tool could fix, so not a refusal of it.
                Err(BridgedCallError::Failed(why)) => Err(CommandError::Failed(why)),
                Err(BridgedCallError::DecisionNeeded(needed)) => {
                    Ok(ToolCallAnswer::DecisionNeeded(needed))
                }
            };
        }
        CallOrigin::Editor(editor_id) => (editor_id, DraftBackend::Shown),
        CallOrigin::Render(editor_id) => (editor_id, DraftBackend::Rendered),
    };
    let call = match call {
        ApiCall::ToNode(call) => call,
        ApiCall::ToOtherTools(call) => {
            let made_up = editors.call_made_up_tool(editor_id, draft_backend, &call);
            return Ok(ToolCallAnswer::Value(made_up.await?));
        }
    };
    // Nobody else is in an editor's simulated backend: what a tool's network
    // tells as it arrives is told here when the draft itself changes it.
    let AnswerWithEvents { value, events } = editors.answer(editor_id, draft_backend, call).await?;
    for event in events {
        emit_node_event(&app, &origin, event);
    }
    Ok(ToolCallAnswer::Value(value))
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

/// Tells the UI what the network of an open tool, or an editor's simulated
/// backend, says, if a tool on show hears of it.
pub fn emit_node_event(app: &AppHandle, origin: &CallOrigin, event: NodeEvent) {
    let origin = origin.clone();
    let _ = match event {
        NodeEvent::Store(StoreEvent::LogGrew(new)) => NewOperationsEvent { origin, new }.emit(app),
        NodeEvent::MembersChanged(topic_id) => MembersChangedEvent { origin, topic_id }.emit(app),
        NodeEvent::EphemeralReceived(message) => EphemeralEvent { origin, message }.emit(app),
        // A tool hears of an operation once it is valid, and of its
        // versions never: the UI reads the change requests as a live list.
        NodeEvent::Store(
            StoreEvent::OperationIngested
            | StoreEvent::VersionPublished(_)
            | StoreEvent::ChangeRequested(_)
            | StoreEvent::ChangeRequestDeclined { .. },
        ) => Ok(()),
    };
}

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, State};
use tauri_specta::Event;

use super::CommandError;
use tool::{
    ExternalDomain, ToolId,
    api::{ApiCall, ExternalPageCall, GrownLog, ONLY_OWN_CODE_CALLS_OTHER_TOOLS},
};
use tool_editor::AnswerWithEvents;
use tool_node::{EphemeralMessage, NodeEvent, TopicId};
use tool_store::StoreEvent;

use crate::editors::Editors;
use tools_runtime::{
    BridgedCallError, DecisionNeeded, ExternalDomainError, ExternalDomainToDecide,
    PersonsDecisions, ToolsRuntime,
};

#[derive(Clone, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum CallOrigin {
    Tool(ToolId),
    DraftOfEditor(String),
    RenderOfEditor(String),
}

/// Answers the bundle the tool runs once moved to its author's newest version, whose files show
/// instead of those that may have begun to.
#[tauri::command]
#[specta::specta]
pub async fn open_tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<tool::BundleHash, CommandError> {
    // Open first, so that its network does not close in between.
    tools.open(tool_id).await?;
    tools.move_to_newest_version(tool_id).await?;
    let node = tools.node_of_open_tool(tool_id).await?;
    Ok(node.tool().bundle().hash())
}

#[tauri::command]
#[specta::specta]
pub async fn close_tool(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
) -> Result<(), CommandError> {
    tools.close(tool_id).await;
    Ok(())
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ToolCallAnswer {
    Value(Value),
    /// Nothing was done: once the person decides, the call is made again.
    DecisionNeeded(Box<DecisionNeeded>),
    ExternalDomainToDecide(ExternalDomainToDecide),
}

fn answer_from_external_domain(
    answer: Result<Value, ExternalDomainError>,
) -> Result<ToolCallAnswer, CommandError> {
    match answer {
        Ok(value) => Ok(ToolCallAnswer::Value(value)),
        Err(ExternalDomainError::Failed(why)) => Err(why.as_str().into()),
        Err(ExternalDomainError::DecisionNeeded(needed)) => {
            Ok(ToolCallAnswer::ExternalDomainToDecide(needed))
        }
    }
}

/// The last two are what the person said of calls to other tools and of external domains, which the
/// interface keeps while the tool is open.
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
    decisions: PersonsDecisions,
    external_domains_allowed_for_now: Vec<ExternalDomain>,
) -> Result<ToolCallAnswer, CommandError> {
    let call =
        ApiCall::parse_from_page(&method, &args).map_err(|why| CommandError::from(why.as_str()))?;
    let AnswerWithEvents { value, events } = match &origin {
        CallOrigin::Tool(tool_id) => {
            // Fails unless the tool is open.
            let node = tools.node_of_open_tool(*tool_id).await?;
            match call {
                ApiCall::ToNode(call) => {
                    return Ok(ToolCallAnswer::Value(node.answer(call).await?));
                }
                ApiCall::ToOwnCode(call) => {
                    let running = tools.run_own_code(*tool_id, call, &decisions);
                    return match Box::pin(running).await {
                        Ok(value) => Ok(ToolCallAnswer::Value(value)),
                        Err(BridgedCallError::Failed(why)) => Err(why.as_str().into()),
                        Err(BridgedCallError::DecisionNeeded(needed)) => {
                            Ok(ToolCallAnswer::DecisionNeeded(needed))
                        }
                    };
                }
                ApiCall::HttpRequest(request) => {
                    let sending = tools.send_http_request(
                        *tool_id,
                        request,
                        &external_domains_allowed_for_now,
                    );
                    let response = Box::pin(sending).await;
                    return answer_from_external_domain(response.map(|response| json!(response)));
                }
                ApiCall::ExternalPage(ExternalPageCall::OpenExternalPage { url }) => {
                    let page = tools
                        .open_external_page(*tool_id, &url, &external_domains_allowed_for_now)
                        .await;
                    return answer_from_external_domain(page.map(|id| json!(id.as_str())));
                }
                ApiCall::ClonedFrom => {
                    return Ok(ToolCallAnswer::Value(json!(tools.cloned_from(*tool_id))));
                }
                ApiCall::ToOtherTools(_) => {
                    return Err(ONLY_OWN_CODE_CALLS_OTHER_TOOLS.into());
                }
            }
        }
        CallOrigin::DraftOfEditor(editor_id) => {
            let editor = editors.get(editor_id)?;
            match call {
                ApiCall::HttpRequest(request) => {
                    let draft = editor.draft_manifest().await;
                    let sending = tools.send_http_request_of_draft(
                        &draft,
                        request,
                        &external_domains_allowed_for_now,
                    );
                    let response = Box::pin(sending).await;
                    return answer_from_external_domain(response.map(|response| json!(response)));
                }
                ApiCall::ExternalPage(ExternalPageCall::OpenExternalPage { url }) => {
                    let draft = editor.draft_manifest().await;
                    let page = tools.open_external_page_of_draft(
                        &draft,
                        &url,
                        &external_domains_allowed_for_now,
                    );
                    return answer_from_external_domain(page.map(|id| json!(id.as_str())));
                }
                call => editor.answer_draft(call).await?,
            }
        }
        CallOrigin::RenderOfEditor(editor_id) => {
            editors.get(editor_id)?.answer_render(call).await?
        }
    };
    // Nobody else is in an editor's simulated backend, so what the draft itself changes is
    // told here.
    for event in events {
        emit_node_event(&app, &origin, event);
    }
    Ok(ToolCallAnswer::Value(value))
}

#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "new-operations")]
pub struct NewOperationsEvent {
    origin: CallOrigin,
    #[serde(flatten)]
    new: GrownLog,
}

#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "members-changed")]
pub struct MembersChangedEvent {
    origin: CallOrigin,
    topic_id: TopicId,
}

/// Something a query the page follows read in another tool changed: which tool, it is not told.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "query-outdated")]
pub struct QueryOutdatedEvent {
    pub origin: CallOrigin,
    pub followed_as: String,
}

/// A draft receives none: nobody else is there.
#[derive(Serialize, Clone, specta::Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "ephemeral-message")]
pub struct EphemeralEvent {
    origin: CallOrigin,
    message: EphemeralMessage,
}

pub fn emit_node_event(app: &AppHandle, origin: &CallOrigin, event: NodeEvent) {
    let origin = origin.clone();
    let _ = match event {
        NodeEvent::Store(StoreEvent::LogGrew(new)) => NewOperationsEvent { origin, new }.emit(app),
        NodeEvent::MembersChanged(topic_id) => MembersChangedEvent { origin, topic_id }.emit(app),
        NodeEvent::EphemeralReceived(message) => EphemeralEvent { origin, message }.emit(app),
        // A tool hears of an operation once it is valid, and never of its versions: the UI
        // reads the change requests as a live list.
        NodeEvent::Store(
            StoreEvent::OperationIngested
            | StoreEvent::VersionPublished(_)
            | StoreEvent::AuthorsChanged
            | StoreEvent::ChangeRequested(_)
            | StoreEvent::ChangeRequestDeclined { .. }
            | StoreEvent::ChangeRequestWithdrawn { .. },
        ) => Ok(()),
    };
}

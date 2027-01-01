//! The page sends `{ id, method, args }` for each call. It hears, as JSON:
//! - `{ kind: "ready", tool, name }` once the tool's node is open, `tool`
//!   being the folder its files are served from;
//! - `{ kind: "linkLeadsNowhere" }` if the link was reset, or never was one, and
//!   the socket closes;
//! - `{ kind: "failed", reason }` if it can't be opened, and the socket closes;
//! - `{ kind: "result", id, value }`, `{ kind: "result", id, error }`, or
//!   `{ kind: "result", id, needsApp: true, error }` for a call only the app
//!   can make, which the page fails with `error` once it has offered the app;
//! - `{ kind: "newOperations", grown }` and `{ kind: "ephemeral", message }`,
//!   as the app tells a tool.
//!
//! Once the tool moves to a newer version the socket closes with the code
//! `NEWER_VERSION`, and the page connects again at once. Once the tool's link is
//! reset it closes with `LINK_LEADS_NOWHERE`, and the page shows the tool no more.

use std::{
    collections::{BTreeSet, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{
    extract::{
        Path, RawQuery, State,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use futures_util::{SinkExt, StreamExt, future::BoxFuture};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{Semaphore, broadcast::error::RecvError, mpsc, oneshot};
use tool::{
    InviteCode, PreferredLanguages, TopicId,
    api::{
        ApiCall, CallToOtherTools, HostCall, NodeCall, ONLY_OWN_CODE_CALLS_OTHER_TOOLS, OwnCodeCall,
    },
    queries_and_mutations::{Definition, OtherToolsError},
};
use tool_node::{CodeToRun, NodeEvent, NodeEvents, OtherTools, ToolNode};
use tool_store::StoreEvent;

use crate::{
    AppState, NEEDS_THE_APP, OpenTools, ReadOnlyAnswer, ViewError, decide_for_viewer,
    invite_code_in,
};

/// More than any call of the tool API that only reads.
const MAX_MESSAGE_BYTES: usize = 64 * 1024;
const CALLS_AT_ONCE: usize = 16;
/// Anyone may run one: less than the app gives it.
const QUERY_LIMIT: Duration = Duration::from_secs(5);
/// The page knows it by this number too.
pub const NEWER_VERSION: u16 = 4000;
/// And by this one.
pub const LINK_LEADS_NOWHERE: u16 = 4001;

#[derive(Deserialize)]
struct ToolCall {
    id: u64,
    method: String,
    #[serde(default)]
    args: Vec<Value>,
}

pub(crate) async fn upgrade(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    Path(invite_code): Path<String>,
    RawQuery(query): RawQuery,
) -> Response {
    let Some(invite_code) = invite_code_in(&invite_code) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let preferred = tool_frame::preferred_languages(query.as_deref());
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve_page_socket(socket, state, invite_code, preferred))
}

/// Why the viewer closes a page's socket, which the page acts upon.
#[derive(Clone, Copy)]
enum Closing {
    NewerVersion,
    LinkLeadsNowhere,
}

impl From<Closing> for CloseFrame {
    fn from(closing: Closing) -> Self {
        let (code, reason) = match closing {
            Closing::NewerVersion => (NEWER_VERSION, "newer version"),
            Closing::LinkLeadsNowhere => (LINK_LEADS_NOWHERE, "the link was reset"),
        };
        CloseFrame {
            code,
            reason: reason.into(),
        }
    }
}

/// While the relay does not answer, whoever is looking goes on.
async fn wait_until_link_leads_nowhere(
    open_tools: &OpenTools,
    invite_code: &InviteCode,
    check_every: Duration,
) {
    loop {
        tokio::time::sleep(check_every).await;
        match open_tools.check_link(invite_code).await {
            Err(ViewError::LinkLeadsNowhere) => return,
            Err(error) => tracing::warn!(%error, "a link in use was not checked"),
            Ok(_) => {}
        }
    }
}

async fn serve_page_socket(
    socket: WebSocket,
    state: AppState,
    invite_code: InviteCode,
    preferred: PreferredLanguages,
) {
    let (mut to_page, mut from_page) = socket.split();
    let watching = match state.open_tools.open_tool_for_viewer(&invite_code).await {
        Ok(watching) => watching,
        Err(error) => {
            tracing::info!(%error, "not shown");
            let told = match error {
                ViewError::LinkLeadsNowhere => json!({ "kind": "linkLeadsNowhere" }),
                error => json!({ "kind": "failed", "reason": error.to_string() }),
            };
            let _ = to_page.send(Message::text(told.to_string())).await;
            let _ = to_page.close().await;
            return;
        }
    };
    let node = watching.node.clone();
    // Listening before the page hears it is ready, so the tool misses
    // nothing between its first read and its first news.
    let events = node.events();
    let ready = json!({
        "kind": "ready",
        "tool": node.tool().id(),
        "name": node.tool().name_for(&preferred),
    });
    if to_page
        .send(Message::text(ready.to_string()))
        .await
        .is_err()
    {
        return;
    }

    let (tell, mut told) = mpsc::channel::<Value>(256);
    let (tell_closing, closing) = oneshot::channel::<Closing>();
    let writing = tokio::spawn(async move {
        let telling = async {
            while let Some(message) = told.recv().await {
                let message = Message::text(message.to_string());
                if to_page.send(message).await.is_err() {
                    return;
                }
            }
        };
        // Whatever the old node has not answered by then, it may never answer.
        let closing = tokio::select! {
            // Closing ends the telling too, just after.
            biased;
            Ok(closing) = closing => Some(closing),
            () = telling => None,
        };
        if let Some(closing) = closing {
            let _ = to_page.send(Message::Close(Some(closing.into()))).await;
        }
    });
    let hearing = tokio::spawn(forward_node_events(node.clone(), events, tell.clone()));
    let calls_at_once = Arc::new(Semaphore::new(CALLS_AT_ONCE));
    let answering = Answering {
        node: node.clone(),
        topics: Arc::new(PageTopics {
            opened: Mutex::default(),
            limit: state.config.limits.topics_per_page,
        }),
        preferred,
        turns_to_query: state.turns_to_query.clone(),
    };

    let taking_calls = async {
        while let Some(Ok(message)) = from_page.next().await {
            let text = match message {
                Message::Text(text) => text,
                Message::Close(_) => break,
                _ => continue,
            };
            let Ok(call) = serde_json::from_str::<ToolCall>(&text) else {
                break;
            };
            let Ok(permit) = calls_at_once.clone().acquire_owned().await else {
                break;
            };
            let (answering, tell) = (answering.clone(), tell.clone());
            tokio::spawn(async move {
                let answer = answer(&answering, call).await;
                let _ = tell.send(answer).await;
                drop(permit);
            });
        }
    };
    tokio::select! {
        () = taking_calls => drop(tell_closing),
        () = watching.wait_until_node_is_replaced() => {
            let _ = tell_closing.send(Closing::NewerVersion);
        }
        () = wait_until_link_leads_nowhere(
            &state.open_tools,
            &invite_code,
            state.config.limits.check_link_every,
        ) => {
            let _ = tell_closing.send(Closing::LinkLeadsNowhere);
        }
    }
    hearing.abort();
    drop(tell);
    let _ = writing.await;
    drop(watching);
}

/// What a page's calls are answered with.
#[derive(Clone)]
struct Answering {
    node: Arc<ToolNode>,
    topics: Arc<PageTopics>,
    preferred: PreferredLanguages,
    turns_to_query: Arc<Semaphore>,
}

async fn answer(answering: &Answering, call: ToolCall) -> Value {
    let Answering { node, topics, .. } = answering;
    let id = call.id;
    let result = |outcome: Result<Value, String>| match outcome {
        Ok(value) => json!({ "kind": "result", "id": id, "value": value }),
        Err(error) => json!({ "kind": "result", "id": id, "error": error }),
    };
    let call = match ApiCall::parse_from_page(&call.method, &call.args) {
        Ok(ApiCall::ToOwnCode(OwnCodeCall::Query { name, input, .. })) => {
            let answer = run_query(answering, &name, &input).await;
            return result(answer);
        }
        // Nothing is read in other tools here.
        Ok(ApiCall::ToOwnCode(OwnCodeCall::UnfollowQuery { .. })) => {
            return result(Ok(Value::Null));
        }
        Ok(ApiCall::ToOwnCode(OwnCodeCall::Mutate { .. })) => return needs_the_app(id),
        Ok(ApiCall::ToNode(call)) => call,
        Ok(ApiCall::ToOtherTools(_)) => {
            return result(Err(ONLY_OWN_CODE_CALLS_OTHER_TOOLS.to_string()));
        }
        Ok(ApiCall::HttpRequest(_) | ApiCall::ExternalPage(_)) => return needs_the_app(id),
        // Only who cloned it knows.
        Ok(ApiCall::ClonedFrom) => return result(Ok(Value::Null)),
        Err(refused) => return result(Err(refused)),
    };
    let call = match decide_for_viewer(call) {
        ReadOnlyAnswer::Ask(call) => call,
        ReadOnlyAnswer::Answer(value) => return result(Ok(value)),
        ReadOnlyAnswer::NeedsApp => return needs_the_app(id),
    };
    result(answer_reading(node, call, topics).await)
}

async fn answer_reading(
    node: &ToolNode,
    call: NodeCall,
    topics: &PageTopics,
) -> Result<Value, String> {
    match &call {
        NodeCall::Host(HostCall::Topic { topic_type, key }) => {
            topics.open(PageTopic::Open(topic_type.clone(), key.clone()))?
        }
        NodeCall::Host(HostCall::JoinGroup { topic_id, .. }) => {
            topics.open(PageTopic::Group(*topic_id))?
        }
        _ => {}
    }
    node.answer(call).await.map_err(|error| error.to_string())
}

/// What it reads is answered as the page itself would be.
async fn run_query(answering: &Answering, name: &str, input: &Value) -> Result<Value, String> {
    let Answering {
        node,
        topics,
        preferred,
        turns_to_query,
    } = answering;
    let _turn = turns_to_query
        .acquire()
        .await
        .map_err(|error| error.to_string())?;
    let answer = async |call| match decide_for_viewer(call) {
        ReadOnlyAnswer::Ask(call) => answer_reading(node, call, topics).await,
        ReadOnlyAnswer::Answer(value) => Ok(value),
        ReadOnlyAnswer::NeedsApp => Err(NEEDS_THE_APP.to_string()),
    };
    let query = node.tool().queries().get(name);
    let query = query.ok_or_else(|| format!("this tool has no queries/{name}/"))?;
    let code = CodeToRun {
        input,
        other_tools: &NoOtherTools,
        texts: &node.tool().texts_for(preferred),
        deadline: Instant::now() + QUERY_LIMIT,
    };
    let reads = Mutex::new(BTreeSet::new());
    let note = |read| {
        reads.lock().expect("never poisoned").insert(read);
    };
    let running = node.run_query_answered_by(query, code, &note, answer);
    let output = running.await.map_err(|error| error.to_string())?;
    let reads = reads.into_inner().expect("never poisoned");
    Ok(json!({ "output": output, "reads": reads }))
}

/// Whoever looks has none here.
struct NoOtherTools;

impl OtherTools for NoOtherTools {
    fn call<'a>(
        &'a self,
        call: CallToOtherTools,
        _definition: &'a Definition,
    ) -> BoxFuture<'a, Result<Value, OtherToolsError>> {
        let answer = call.result_when_no_tool_answers();
        Box::pin(async move { answer.map_err(OtherToolsError::Failed) })
    }
}

fn needs_the_app(id: impl serde::Serialize) -> Value {
    json!({ "kind": "result", "id": id, "needsApp": true, "error": NEEDS_THE_APP })
}

#[derive(PartialEq, Eq, Hash)]
enum PageTopic {
    /// By its type and its key.
    Open(String, String),
    Group(TopicId),
}

/// Anyone may open a page: without `limit` it could have the viewer sync any
/// number of topics.
struct PageTopics {
    opened: Mutex<HashSet<PageTopic>>,
    limit: usize,
}

impl PageTopics {
    fn open(&self, topic: PageTopic) -> Result<(), String> {
        let mut opened = self.opened.lock().expect("never poisoned");
        if opened.contains(&topic) || opened.len() < self.limit {
            opened.insert(topic);
            return Ok(());
        }
        Err(format!(
            "This tool reads more than {} topics, more than can be shown without the app",
            self.limit
        ))
    }
}

async fn forward_node_events(
    node: Arc<ToolNode>,
    mut events: NodeEvents,
    tell: mpsc::Sender<Value>,
) {
    loop {
        let heard = match events.recv().await {
            Ok(event) => vec![event],
            // Some went unheard: how long each log is now says it all again.
            Err(RecvError::Lagged(_)) => node.events_to_catch_up().unwrap_or_default(),
            Err(RecvError::Closed) => return,
        };
        for event in heard {
            let told = match event {
                NodeEvent::Store(StoreEvent::LogGrew(grown)) => {
                    json!({ "kind": "newOperations", "grown": grown })
                }
                NodeEvent::MembersChanged(topic_id) => {
                    json!({ "kind": "membersChanged", "topicId": topic_id })
                }
                NodeEvent::EphemeralReceived(message) => {
                    json!({ "kind": "ephemeral", "message": message })
                }
                _ => continue,
            };
            if tell.send(told).await.is_err() {
                return;
            }
        }
    }
}

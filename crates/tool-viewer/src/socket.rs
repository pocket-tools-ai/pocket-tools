//! The page sends `{ id, method, args }` for each call. It hears, as JSON:
//! - `{ kind: "ready", tool, name }` once the tool's node is open, `tool`
//!   being the folder its files are served from;
//! - `{ kind: "startsEmpty", name, icon }` for a tool without an owner, which has
//!   nothing to show, and the socket closes;
//! - `{ kind: "failed", reason }` if it can't be opened, and the socket closes;
//! - `{ kind: "result", id, value }`, `{ kind: "result", id, error }`, or
//!   `{ kind: "result", id, needsApp: true, error }` for a call only the app
//!   can make, which the page fails with `error` once it has offered the app;
//! - `{ kind: "newOperations", grown }` and `{ kind: "ephemeral", message }`,
//!   as the app tells a tool.
//!
//! Once the tool moves to a newer version the socket closes with the code
//! `NEWER_VERSION`, and the page connects again at once.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use axum::{
    extract::{
        Path, State,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{broadcast::error::RecvError, mpsc, oneshot};
use tool::BundleHash;
use tool::api::{ApiCall, HostCall, NodeCall};
use tool_node::{NodeEvent, NodeEvents, ToolNode};
use tool_store::StoreEvent;

use crate::{AppState, NEEDS_THE_APP, ReadOnlyAnswer, ViewError, bundle_in, decide_for_viewer};

/// More than any call of the tool API that only reads.
const MAX_MESSAGE_BYTES: usize = 64 * 1024;
const CALLS_AT_ONCE: usize = 16;
/// The page knows it by this number too.
pub const NEWER_VERSION: u16 = 4000;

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
    Path(bundle): Path<String>,
) -> Response {
    let Some(bundle) = bundle_in(&bundle) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ws.max_message_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve_page_socket(socket, state, bundle))
}

async fn serve_page_socket(socket: WebSocket, state: AppState, bundle: BundleHash) {
    let (mut to_page, mut from_page) = socket.split();
    let watching = match state.open_tools.open_tool_for_viewer(bundle).await {
        Ok(watching) => watching,
        Err(error) => {
            tracing::info!(%bundle, %error, "not shown");
            let told = match error {
                ViewError::WithoutOwner { name, icon } => {
                    json!({ "kind": "startsEmpty", "name": name, "icon": icon })
                }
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
        "name": node.tool().name(),
    });
    if to_page
        .send(Message::text(ready.to_string()))
        .await
        .is_err()
    {
        return;
    }

    let (tell, mut told) = mpsc::channel::<Value>(256);
    let (tell_replaced, replaced) = oneshot::channel::<()>();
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
        let is_replaced = tokio::select! {
            // Being replaced ends the telling too, just after.
            biased;
            Ok(()) = replaced => true,
            () = telling => false,
        };
        if is_replaced {
            let newer_version = CloseFrame {
                code: NEWER_VERSION,
                reason: "newer version".into(),
            };
            let _ = to_page.send(Message::Close(Some(newer_version))).await;
        }
    });
    let hearing = tokio::spawn(forward_node_events(node.clone(), events, tell.clone()));
    let calls_at_once = Arc::new(tokio::sync::Semaphore::new(CALLS_AT_ONCE));
    let topics = Arc::new(PageTopics {
        opened: Mutex::default(),
        limit: state.config.limits.topics_per_page,
    });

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
            let (node, tell, topics) = (node.clone(), tell.clone(), topics.clone());
            tokio::spawn(async move {
                let answer = answer(&node, call, &topics).await;
                let _ = tell.send(answer).await;
                drop(permit);
            });
        }
    };
    tokio::select! {
        () = taking_calls => drop(tell_replaced),
        () = watching.wait_until_node_is_replaced() => {
            let _ = tell_replaced.send(());
        }
    }
    hearing.abort();
    drop(tell);
    let _ = writing.await;
    drop(watching);
}

async fn answer(node: &ToolNode, call: ToolCall, topics: &PageTopics) -> Value {
    let id = call.id;
    let result = |outcome: Result<Value, String>| match outcome {
        Ok(value) => json!({ "kind": "result", "id": id, "value": value }),
        Err(error) => json!({ "kind": "result", "id": id, "error": error }),
    };
    let call = match ApiCall::parse(&call.method, &call.args) {
        Ok(ApiCall::ToNode(call)) => call,
        // Whoever looks has no other tools here.
        Ok(ApiCall::ToOtherTools(call)) => return result(call.result_when_no_tool_answers()),
        Ok(ApiCall::HttpRequest(_)) => return needs_the_app(id),
        Err(refused) => return result(Err(refused)),
    };
    let call = match decide_for_viewer(call) {
        ReadOnlyAnswer::Ask(call) => call,
        ReadOnlyAnswer::Answer(value) => return result(Ok(value)),
        ReadOnlyAnswer::NeedsApp => return needs_the_app(id),
    };
    if let NodeCall::Host(HostCall::Topic { topic_type, key }) = &call
        && let Err(refused) = topics.open(topic_type, key)
    {
        return result(Err(refused));
    }
    result(node.answer(call).await.map_err(|error| error.to_string()))
}

fn needs_the_app(id: impl serde::Serialize) -> Value {
    json!({ "kind": "result", "id": id, "needsApp": true, "error": NEEDS_THE_APP })
}

/// Anyone may open a page: without `limit` it could have the viewer sync any
/// number of topics.
struct PageTopics {
    opened: Mutex<HashSet<(String, String)>>,
    limit: usize,
}

impl PageTopics {
    fn open(&self, topic_type: &str, key: &str) -> Result<(), String> {
        let mut opened = self.opened.lock().expect("never poisoned");
        let topic = (topic_type.to_string(), key.to_string());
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

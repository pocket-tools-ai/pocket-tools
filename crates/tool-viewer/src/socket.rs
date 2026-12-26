//! The bridge between a tool's frame in someone's browser and the tool's
//! node here: the page around the frame passes on the tool's calls, and
//! hears back their answers and what the tool hears in the app: new
//! operations, and short-lived messages.
//!
//! The page sends `{ id, method, args }` for each call. It hears, as JSON:
//! - `{ kind: "ready", tool, name }` once the tool's node is open, `tool`
//!   being the folder its files are served from;
//! - `{ kind: "failed", reason }` if it can't be, and the socket closes;
//! - `{ kind: "result", id, value }`, `{ kind: "result", id, error }`, or
//!   `{ kind: "result", id, needsApp: true, error }` for a call only the app
//!   can make, which the page fails with `error` once it has offered the app;
//! - `{ kind: "newOperations", grown }` and `{ kind: "ephemeral", message }`,
//!   as the app tells a tool.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use axum::{
    extract::{
        Path, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{broadcast::error::RecvError, mpsc};
use tool::BundleHash;
use tool::api::{ApiCall, HostCall, NodeCall};
use tool_node::{NodeEvent, NodeEvents, ToolNode};
use tool_store::StoreEvent;

use crate::{AppState, NEEDS_THE_APP, ReadOnlyAnswer, bundle_in, decide_for_viewer};

/// More than any call of the tool API that only reads.
const MAX_MESSAGE_BYTES: usize = 64 * 1024;
/// Calls answered at once for one page: more wait.
const CALLS_AT_ONCE: usize = 16;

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
    let watching = match state.viewers.open_tool_for_viewer(bundle).await {
        Ok(watching) => watching,
        Err(error) => {
            tracing::info!(%bundle, %error, "not shown");
            let failed = json!({ "kind": "failed", "reason": error.to_string() });
            let _ = to_page.send(Message::text(failed.to_string())).await;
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

    // Everything for the page goes through one writer.
    let (tell, mut told) = mpsc::channel::<Value>(256);
    let writing = tokio::spawn(async move {
        while let Some(message) = told.recv().await {
            if to_page
                .send(Message::text(message.to_string()))
                .await
                .is_err()
            {
                return;
            }
        }
    });
    let hearing = tokio::spawn(forward_node_events(node.clone(), events, tell.clone()));
    let calls_at_once = Arc::new(tokio::sync::Semaphore::new(CALLS_AT_ONCE));
    let topics = Arc::new(PageTopics {
        opened: Mutex::default(),
        limit: state.config.limits.topics_per_page,
    });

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
        Err(refused) => return result(Err(refused)),
    };
    let call = match decide_for_viewer(call) {
        ReadOnlyAnswer::Ask(call) => call,
        ReadOnlyAnswer::Answer(value) => return result(Ok(value)),
        ReadOnlyAnswer::NeedsApp => {
            return json!({ "kind": "result", "id": id, "needsApp": true, "error": NEEDS_THE_APP });
        }
    };
    if let NodeCall::Host(HostCall::Topic { topic_type, key }) = &call
        && let Err(refused) = topics.open(topic_type, key)
    {
        return result(Err(refused));
    }
    result(node.answer(call).await.map_err(|error| error.to_string()))
}

/// The topics a page had the viewer open. Anyone may open a page, and have
/// the tool subscribe to any number of keys: past `limit`, a new one is
/// refused.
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

/// What the tool hears, as the app tells it.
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

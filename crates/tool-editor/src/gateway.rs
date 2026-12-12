//! The coding model behind the agent gateway: the gateway holds the key and picks
//! the model; this speaks the Messages API to it, and sends the session of
//! whoever is signed in along.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{Value, json};

use crate::model::{Block, Message, Model, ModelError, Request, Role};

/// What one message of the model may weigh. A whole file fits; the gateway
/// may allow less.
const MAX_TOKENS: u32 = 16_000;
/// The model thinks and writes files: slow, but not this slow.
const PATIENCE: Duration = Duration::from_secs(300);

/// The session of whoever is signed in right now, as the agent gateway gave
/// it out: the gateway takes what a call costs from their plan's credits.
/// None if nobody is. Shared with whoever signs people in.
pub type Session = Arc<Mutex<Option<String>>>;

pub struct GatewayModel {
    http: reqwest::Client,
    url: String,
    session: Session,
}

impl GatewayModel {
    /// `gateway_url` is where the agent gateway answers, such as
    /// `https://agents.einesdebutxaca.cat`.
    pub fn new(gateway_url: &str, session: Session) -> Self {
        GatewayModel {
            http: reqwest::Client::new(),
            url: format!("{}/coding/messages", gateway_url.trim_end_matches('/')),
            session,
        }
    }
}

fn block_json(block: &Block) -> Value {
    match block {
        Block::Text(text) => json!({ "type": "text", "text": text }),
        Block::ToolUse { id, name, input } => {
            json!({ "type": "tool_use", "id": id, "name": name, "input": input })
        }
        Block::ToolResult {
            tool_use_id,
            content,
            is_error,
        } => json!({
            "type": "tool_result",
            "tool_use_id": tool_use_id,
            "content": content,
            "is_error": is_error,
        }),
        Block::Opaque(value) => value.clone(),
    }
}

fn message_json(message: &Message) -> Value {
    let role = match message.role {
        Role::User => "user",
        Role::Assistant => "assistant",
    };
    let content: Vec<Value> = message.content.iter().map(block_json).collect();
    json!({ "role": role, "content": content })
}

pub(crate) fn request_json(request: &Request<'_>) -> Value {
    let tools: Vec<Value> = request
        .tools
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "input_schema": tool.input_schema,
            })
        })
        .collect();
    let messages: Vec<Value> = request.messages.iter().map(message_json).collect();
    json!({
        "max_tokens": MAX_TOKENS,
        "system": request.system,
        "tools": tools,
        "messages": messages,
    })
}

fn block_from(value: Value) -> Block {
    let field = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_string);
    match (value.get("type").and_then(Value::as_str), &value) {
        (Some("text"), _) => match field("text") {
            Some(text) => Block::Text(text),
            None => Block::Opaque(value),
        },
        (Some("tool_use"), _) => match (field("id"), field("name")) {
            (Some(id), Some(name)) => Block::ToolUse {
                id,
                name,
                input: value.get("input").cloned().unwrap_or(Value::Null),
            },
            _ => Block::Opaque(value),
        },
        _ => Block::Opaque(value),
    }
}

/// The content of the model's message in a Messages API answer.
pub(crate) fn blocks_from(mut answer: Value) -> Result<Vec<Block>, ModelError> {
    let unexpected = |what: &str| ModelError::Unexpected(what.to_string());
    match answer.get("stop_reason").and_then(Value::as_str) {
        Some("max_tokens") => return Err(ModelError::CutShort),
        Some("refusal") => {
            return Err(ModelError::Refused {
                status: 200,
                message: "it would not go on with this request".to_string(),
            });
        }
        _ => {}
    }
    match answer.get_mut("content").map(Value::take) {
        Some(Value::Array(content)) => Ok(content.into_iter().map(block_from).collect()),
        _ => Err(unexpected("an answer without content")),
    }
}

/// What went wrong, in the words of whoever refused: the gateway and the
/// Messages API both answer `{ "error": … }`.
fn refusal(body: &str) -> String {
    let told = serde_json::from_str::<Value>(body).ok().and_then(|body| {
        let error = body.get("error")?;
        let message = error.get("message").unwrap_or(error);
        message.as_str().map(str::to_string)
    });
    told.unwrap_or_else(|| body.chars().take(300).collect())
}

#[async_trait::async_trait]
impl Model for GatewayModel {
    async fn respond(&self, request: Request<'_>) -> Result<Vec<Block>, ModelError> {
        let unreachable = |error: reqwest::Error| ModelError::Unreachable(error.to_string());
        let call = request_json(&request);
        let mut sent = self.http.post(&self.url).timeout(PATIENCE).json(&call);
        let session = (self.session.lock())
            .expect("nothing panics while holding it")
            .clone();
        if let Some(session) = session {
            sent = sent.bearer_auth(session);
        }
        let response = sent.send().await.map_err(unreachable)?;
        let status = response.status();
        let body = response.text().await.map_err(unreachable)?;
        match status {
            // The agent gateway's own refusals: the model's provider never
            // answers these through it for a call that is well made.
            reqwest::StatusCode::UNAUTHORIZED => return Err(ModelError::SignedOut),
            reqwest::StatusCode::PAYMENT_REQUIRED => return Err(ModelError::Unpaid),
            _ => {}
        }
        if !status.is_success() {
            return Err(ModelError::Refused {
                status: status.as_u16(),
                message: refusal(&body),
            });
        }
        let answer = serde_json::from_str(&body)
            .map_err(|error| ModelError::Unexpected(error.to_string()))?;
        blocks_from(answer)
    }
}

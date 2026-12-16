//! The coding model behind the agent gateway: the gateway holds the key and picks
//! the model; this speaks the Messages API to it, and sends the session of
//! whoever is signed in along.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::model::{Block, Model, ModelError, Request};

/// What one message of the model may weigh. A whole file fits; the gateway
/// may allow less.
const MAX_TOKENS: u32 = 16_000;
/// The model thinks and writes files: slow, but not this slow.
const PATIENCE: Duration = Duration::from_secs(300);
const MAX_REFUSAL_CHARS: usize = 300;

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

#[derive(Serialize)]
struct Call<'a> {
    max_tokens: u32,
    #[serde(flatten)]
    request: &'a Request<'a>,
}

#[derive(Deserialize)]
struct Answer {
    stop_reason: Option<StopReason>,
    content: Option<Vec<Block>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum StopReason {
    MaxTokens,
    Refusal,
    #[serde(other)]
    Other,
}

impl Answer {
    fn blocks(self) -> Result<Vec<Block>, ModelError> {
        match self.stop_reason {
            Some(StopReason::MaxTokens) => return Err(ModelError::CutShort),
            Some(StopReason::Refusal) => {
                return Err(ModelError::Refused {
                    status: 200,
                    message: "it would not go on with this request".to_string(),
                });
            }
            Some(StopReason::Other) | None => {}
        }
        let content = self.content;
        content.ok_or_else(|| ModelError::Unexpected("an answer without content".to_string()))
    }
}

/// The gateway and the Messages API both refuse with `{ "error": … }`: the
/// gateway in its own words, the API with them under `message`.
#[derive(Deserialize)]
struct Refusal {
    error: Told,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Told {
    Plainly(String),
    UnderMessage { message: String },
}

fn refusal(body: &str) -> String {
    match serde_json::from_str(body) {
        Ok(Refusal {
            error: Told::Plainly(message) | Told::UnderMessage { message },
        }) => message,
        Err(_) => body.chars().take(MAX_REFUSAL_CHARS).collect(),
    }
}

#[async_trait::async_trait]
impl Model for GatewayModel {
    async fn respond(&self, request: Request<'_>) -> Result<Vec<Block>, ModelError> {
        let unreachable = |error: reqwest::Error| ModelError::Unreachable(error.to_string());
        let call = Call {
            max_tokens: MAX_TOKENS,
            request: &request,
        };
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
        let answer: Answer = serde_json::from_str(&body)
            .map_err(|error| ModelError::Unexpected(error.to_string()))?;
        answer.blocks()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::{Message, Role, ToolSpec};

    #[test]
    fn a_call_is_written_as_the_messages_api_reads_it() {
        let thinking = json!({ "type": "thinking", "thinking": "hm", "signature": "s" });
        let messages = [
            Message::user("Change request: x"),
            Message {
                role: Role::Assistant,
                content: vec![
                    Block::Opaque(thinking.clone()),
                    Block::ToolUse {
                        id: "call-1".to_string(),
                        name: "read_file".to_string(),
                        input: json!({ "path": "index.html" }),
                    },
                ],
            },
            Message {
                role: Role::User,
                content: vec![Block::ToolResult {
                    tool_use_id: "call-1".to_string(),
                    content: "<h1>Hola</h1>".to_string(),
                    is_error: false,
                }],
            },
        ];
        let tools = [ToolSpec {
            name: "list_files",
            description: "Lists.",
            input_schema: json!({ "type": "object", "properties": {} }),
        }];
        let request = Request {
            system: "You change a tool.",
            tools: &tools,
            messages: &messages,
        };

        let call = serde_json::to_value(Call {
            max_tokens: MAX_TOKENS,
            request: &request,
        });

        assert_eq!(
            call.unwrap(),
            json!({
                "max_tokens": 16_000,
                "system": "You change a tool.",
                "tools": [{
                    "name": "list_files",
                    "description": "Lists.",
                    "input_schema": { "type": "object", "properties": {} },
                }],
                "messages": [
                    { "role": "user", "content": [{ "type": "text", "text": "Change request: x" }] },
                    { "role": "assistant", "content": [
                        thinking,
                        { "type": "tool_use", "id": "call-1", "name": "read_file", "input": { "path": "index.html" } },
                    ] },
                    { "role": "user", "content": [{
                        "type": "tool_result",
                        "tool_use_id": "call-1",
                        "content": "<h1>Hola</h1>",
                        "is_error": false,
                    }] },
                ],
            })
        );
    }

    fn blocks(answer: serde_json::Value) -> Result<Vec<Block>, ModelError> {
        serde_json::from_value::<Answer>(answer).unwrap().blocks()
    }

    #[test]
    fn what_the_model_says_is_read_and_the_rest_kept_as_it_came() {
        let thinking = json!({ "type": "thinking", "thinking": "hm", "signature": "s" });
        let wordless = json!({ "type": "text" });
        let nameless = json!({ "type": "tool_use", "id": "call-2" });
        let answer = json!({
            "stop_reason": "tool_use",
            "content": [
                thinking,
                { "type": "text", "text": "Hola", "citations": null },
                { "type": "tool_use", "id": "call-1", "name": "list_files" },
                wordless,
                nameless,
            ],
        });

        assert_eq!(
            blocks(answer).unwrap(),
            [
                Block::Opaque(thinking),
                Block::text("Hola"),
                Block::ToolUse {
                    id: "call-1".to_string(),
                    name: "list_files".to_string(),
                    input: serde_json::Value::Null,
                },
                Block::Opaque(wordless),
                Block::Opaque(nameless),
            ]
        );
    }

    #[test]
    fn an_answer_that_stopped_short_is_no_answer() {
        assert_eq!(
            blocks(json!({ "stop_reason": "max_tokens", "content": [] })),
            Err(ModelError::CutShort)
        );
        assert!(matches!(
            blocks(json!({ "stop_reason": "refusal" })),
            Err(ModelError::Refused { status: 200, .. })
        ));
        assert_eq!(
            blocks(json!({ "stop_reason": "end_turn" })),
            Err(ModelError::Unexpected(
                "an answer without content".to_string()
            ))
        );
    }

    #[test]
    fn a_refusal_is_told_in_the_words_of_whoever_refused() {
        assert_eq!(refusal(r#"{ "error": "no credits" }"#), "no credits");
        assert_eq!(
            refusal(r#"{ "error": { "type": "overloaded_error", "message": "Overloaded" } }"#),
            "Overloaded"
        );
        assert_eq!(
            refusal("<html>Bad gateway</html>"),
            "<html>Bad gateway</html>"
        );
    }
}

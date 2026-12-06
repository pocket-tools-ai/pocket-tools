use serde_json::{Value, json};
use tokio::sync::Mutex;

use std::sync::Arc;

use coding_agent::{AgentError, CodingAgent};
use sandbox::Sandbox;
use schema::SchemaValidator;
use tool::ToolBundle;

use crate::{MessagesApi, tools};

const MODEL: &str = "claude-sonnet-5-5";
const MAX_OUTPUT_TOKENS: u32 = 16_000;
/// Requests to the model for one change, counting every round of tool calls.
const MAX_STEPS: usize = 60;
/// Times the model may hand back a tool that still fails `check`.
const MAX_BROKEN_HANDBACKS: usize = 3;

const ROLE: &str =
    "You change a small app (a \"tool\") for someone who is not a programmer and who is \
talking to you out loud. They only see and use the tool; they never see code or file names.

This is a conversation: a request may refer to an earlier one (\"a bit smaller\", \"undo that\"). \
Start by reading AGENTS.md if you have not yet, then read only the files the request touches. Old \
file contents in this conversation may have been cleared to save space; read a file again \
whenever you need it. Make the smallest change \
that does what was asked, with edit_file on the lines involved. Run check after your last edit and \
fix whatever it reports.

When you are done, answer with one or two short sentences that will be read aloud: say what is \
different now, in the language the request was made in, in everyday words. Do not mention files, \
code, or the steps you took. If you could not do what was asked, say so plainly and say why.";

/// Runs edits as one ongoing conversation with Claude, which works on the
/// tool's files through a handful of file tools. Make one per editing
/// session and drop it when the session ends.
pub struct ClaudeAgent<Api> {
    api: Api,
    system: String,
    validator: Arc<dyn SchemaValidator + Send + Sync>,
    sandbox: Arc<dyn Sandbox + Send + Sync>,
    /// Held for a whole edit: the next request has to wait for this one,
    /// whose turns it builds on.
    conversation: Mutex<Vec<Value>>,
}

impl<Api: MessagesApi> ClaudeAgent<Api> {
    /// `instructions` is what the app knows about how every tool is built;
    /// `validator` and `sandbox` check that a tool still works after a change.
    pub fn new(
        api: Api,
        instructions: &str,
        validator: Arc<dyn SchemaValidator + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
    ) -> Self {
        ClaudeAgent {
            api,
            system: format!("{ROLE}\n\n{instructions}"),
            validator,
            sandbox,
            conversation: Mutex::new(Vec::new()),
        }
    }

    fn check(&self, bundle: &ToolBundle) -> Vec<String> {
        coding_agent::check(bundle, self.validator.as_ref(), self.sandbox.as_ref())
    }

    fn request_body(&self, messages: &[Value]) -> Value {
        json!({
            "model": MODEL,
            "max_tokens": MAX_OUTPUT_TOKENS,
            "output_config": { "effort": "medium" },
            // Caches everything up to the newest message, so each step pays in
            // full only for what was added since the previous one.
            "cache_control": { "type": "ephemeral" },
            "system": [{
                "type": "text",
                "text": self.system,
                "cache_control": { "type": "ephemeral" },
            }],
            "tools": tools::definitions(),
            // If a safety classifier declines, the API reruns the request on
            // the model it picks for that kind of decline.
            "fallbacks": "default",
            // Old file reads go stale and pile up over a long session. The API
            // drops them from what the model sees, not from the conversation we
            // send, so the history stays append-only. Clearing a lot at once
            // keeps the cache rewrites it causes rare.
            "context_management": {
                "edits": [{
                    "type": "clear_tool_uses_20250919",
                    "trigger": { "type": "input_tokens", "value": 40_000 },
                    "keep": { "type": "tool_uses", "value": 6 },
                    "clear_at_least": { "type": "input_tokens", "value": 15_000 },
                }],
            },
            "messages": messages,
        })
    }
}

fn tool_results(
    bundle: &mut ToolBundle,
    check: &dyn Fn(&ToolBundle) -> Vec<String>,
    content: &Value,
) -> Vec<Value> {
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    blocks
        .iter()
        .filter(|block| block["type"] == "tool_use")
        .map(|call| {
            let name = call["name"].as_str().unwrap_or_default();
            let outcome = tools::run(bundle, check, name, &call["input"]);
            let failed = outcome.is_err();
            json!({
                "type": "tool_result",
                "tool_use_id": call["id"],
                "content": outcome.unwrap_or_else(|error| error),
                "is_error": failed,
            })
        })
        .collect()
}

fn spoken_answer(content: &Value) -> String {
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    let texts: Vec<&str> = blocks
        .iter()
        .filter(|block| block["type"] == "text")
        .filter_map(|block| block["text"].as_str())
        .collect();
    texts.join("\n").trim().to_string()
}

impl<Api: MessagesApi + Sync> ClaudeAgent<Api> {
    async fn run_turn(
        &self,
        messages: &mut Vec<Value>,
        bundle: &mut ToolBundle,
    ) -> Result<String, AgentError> {
        let mut broken_handbacks = 0;

        for _ in 0..MAX_STEPS {
            let response = self.api.create(&self.request_body(messages)).await?;
            let content = &response["content"];
            // Sent back exactly as received: the API needs its own thinking
            // and tool-call blocks unchanged to continue the conversation.
            messages.push(json!({ "role": "assistant", "content": content }));

            match response["stop_reason"].as_str() {
                Some("tool_use") => {
                    // Every result of one answer goes back in a single message.
                    let results = tool_results(bundle, &|bundle| self.check(bundle), content);
                    messages.push(json!({ "role": "user", "content": results }));
                }
                Some("pause_turn") => {}
                Some("end_turn") => {
                    let problems = self.check(bundle);
                    if problems.is_empty() {
                        return Ok(spoken_answer(content));
                    }
                    broken_handbacks += 1;
                    if broken_handbacks > MAX_BROKEN_HANDBACKS {
                        return Err(AgentError::StillBroken(problems));
                    }
                    messages.push(json!({
                        "role": "user",
                        "content": format!(
                            "{}\nFix this before answering.",
                            tools::check_report(&problems)
                        ),
                    }));
                }
                Some("refusal") => return Err(AgentError::Refused),
                Some("max_tokens") => return Err(AgentError::CutOff),
                other => {
                    return Err(AgentError::UnexpectedAnswer(format!(
                        "stop_reason {other:?}"
                    )));
                }
            }
        }
        Err(AgentError::TooManySteps)
    }
}

impl<Api: MessagesApi + Sync> CodingAgent for ClaudeAgent<Api> {
    async fn edit(&self, request: &str, bundle: &mut ToolBundle) -> Result<String, AgentError> {
        let mut conversation = self.conversation.lock().await;
        let before = conversation.len();
        conversation.push(json!({ "role": "user", "content": request }));
        let outcome = self.run_turn(&mut conversation, bundle).await;
        if outcome.is_err() {
            // A failed turn can end on a tool call with no result, which the
            // API would refuse to continue from. Dropping the whole turn from
            // the end keeps everything before it valid. Whoever asked decides
            // whether to keep the half-changed bundle; the model reads the
            // files again when it needs to.
            conversation.truncate(before);
        }
        outcome
    }
}

use std::{
    convert::Infallible,
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use serde_json::{Map, Value, json};
use tokio::sync::mpsc;

use crate::{
    AppState,
    credits::Payer,
    models::{CODING, CodingUsage},
    refusal::Refusal,
    session,
};

/// What a phone may say in a call. The rest is the gateway's to say (which
/// model, with what key, that it streams) or nobody's (server-side tools).
const FIELDS_FROM_PHONE: [&str; 4] = ["system", "messages", "tools", "tool_choice"];
/// The `anthropic-version` whose answers the app reads.
const ANTHROPIC_VERSION: &str = "2023-06-01";
/// What lets a call say what to do with a thinking block whose conversation
/// changed since it was thought.
const THINKING_BINDING_BETA: &str = "thinking-binding-controls-2026-08-01";
/// The most one message of the model may weigh, whatever a phone asks.
const MAX_TOKENS: u64 = 32_000;
/// Fewer than this is not worth a call: a short answer, or one small file.
const MIN_TOKENS: u64 = 1_000;
// What a call reads is only known once the model has read it. Before, it
// is guessed from its size at about what English and code take a token,
// and priced as written to the cache, the dearest way to read. What a call
// cut off wrote is guessed the same way from what came back of it.
const ESTIMATED_BYTES_PER_TOKEN: u64 = 4;
/// How hard the model thinks: `medium` for coding with tools.
const EFFORT: &str = "medium";
/// How long the model may think before it starts answering.
const FIRST_ANSWER_TIMEOUT: Duration = Duration::from_secs(300);
/// The provider pings while it thinks: an answer that says nothing for this
/// long has broken off.
const SILENT_STREAM_TIMEOUT: Duration = Duration::from_secs(120);

/// How often one call may search the web. Each search costs on top of the
/// tokens, and its results are read as the call's own input.
const MAX_WEB_SEARCHES: u64 = 3;
/// How many pages one call may read. Fetching costs nothing but what the
/// page adds to what the call reads, which this caps.
const MAX_PAGES_READ: u64 = 3;
const MAX_TOKENS_PER_PAGE: u64 = 10_000;
/// About what one search's results add to what the call reads.
const ESTIMATED_TOKENS_PER_SEARCH: u64 = 8_000;

/// The tools offered, as the gateway passes them on, and which of the
/// provider's it runs for the call. A tool the phone runs itself has a name,
/// a description and a schema. Of the provider's own, which it runs and
/// bills for, only searching the web and reading a page are let through,
/// within the gateway's limits, whatever the phone asked of them. In their
/// basic versions: the newer ones bring the provider's code execution with
/// them, which the model reached for unasked and which cannot see the tool.
/// Where the phone has the prompt cached up to stays as it asked.
fn allowed_tools(tools: &Value) -> Result<(Value, ProviderTools), Refusal> {
    let tools = tools.as_array().ok_or(Refusal::ToolsTheProviderRuns)?;
    let mut provider = ProviderTools::default();
    let allowed = tools.iter().map(|tool| {
        let kind = tool.get("type").and_then(Value::as_str);
        let name = tool.get("name").and_then(Value::as_str);
        let mut theirs = match (kind, name) {
            (None | Some("custom"), _) if tool.get("input_schema").is_some() => {
                return Ok(tool.clone());
            }
            (Some(kind), Some("web_search")) if kind.starts_with("web_search_") => {
                provider.searches = true;
                json!({
                    "type": "web_search_20250305",
                    "name": "web_search",
                    "max_uses": MAX_WEB_SEARCHES,
                })
            }
            (Some(kind), Some("web_fetch")) if kind.starts_with("web_fetch_") => {
                provider.fetches = true;
                json!({
                    "type": "web_fetch_20250910",
                    "name": "web_fetch",
                    "max_uses": MAX_PAGES_READ,
                    "max_content_tokens": MAX_TOKENS_PER_PAGE,
                })
            }
            _ => return Err(Refusal::ToolsTheProviderRuns),
        };
        if let Some(cached) = tool.get("cache_control") {
            theirs["cache_control"] = cached.clone();
        }
        Ok(theirs)
    });
    let allowed = allowed.collect::<Result<Vec<_>, _>>()?;
    Ok((Value::Array(allowed), provider))
}

#[derive(Clone, Copy, Default)]
struct ProviderTools {
    searches: bool,
    fetches: bool,
}

impl ProviderTools {
    /// The most the provider's tools may add to what a call costs.
    fn max_usage(self) -> CodingUsage {
        let mut usage = CodingUsage::default();
        let mut read = 0;
        if self.searches {
            usage.server_tool_use.web_search_requests = MAX_WEB_SEARCHES;
            read += MAX_WEB_SEARCHES * ESTIMATED_TOKENS_PER_SEARCH;
        }
        if self.fetches {
            read += MAX_PAGES_READ * MAX_TOKENS_PER_PAGE;
        }
        usage.cache_creation_input_tokens = Some(read);
        usage
    }
}

/// What one call is charged once it ends.
enum Cost {
    Used(CodingUsage),
    /// What it was let in for: the model may have read and written that
    /// much, and did not say.
    AllThatWasReserved,
}

async fn charge(payer: Option<Payer>, cost: Cost) {
    let Some(payer) = payer else { return };
    let credits = match cost {
        Cost::Used(usage) => CODING.credits_for(&usage),
        Cost::AllThatWasReserved => payer.reserved(),
    };
    payer.charge(credits).await;
}

/// Relays one call to the coding model's Messages API, at the API's own
/// path, and streams its answer back event by event as it comes, errors
/// too, for whoever is signed in and holds a plan with credits left. What
/// the answer cost is taken from them once it ends. A phone that hangs up
/// hangs up on the provider too, and pays for what was written until then.
pub(crate) async fn messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(asked): Json<Value>,
) -> Result<Response, Refusal> {
    if state.config.coding.api_key.is_none() {
        return Err(Refusal::CodingModelNotSetUp);
    }
    let Value::Object(asked) = asked else {
        return Err(Refusal::CallNotAnObject);
    };
    let (tools, provider_tools) = match asked.get("tools") {
        Some(tools) => {
            let (tools, provider) = allowed_tools(tools)?;
            (Some(tools), provider)
        }
        None => (None, ProviderTools::default()),
    };
    let mut call = Map::new();
    for field in FIELDS_FROM_PHONE {
        if let Some(value) = asked.get(field) {
            call.insert(field.to_string(), value.clone());
        }
    }
    if let Some(tools) = tools {
        call.insert("tools".to_string(), tools);
    }
    call.insert("model".to_string(), CODING.name.into());
    call.insert("stream".to_string(), true.into());
    // The model thinks as it does without the field; a thinking block whose
    // conversation the phone has since shortened is left out, instead of
    // the whole call being refused.
    call.insert(
        "thinking".to_string(),
        json!({ "type": "adaptive", "block_binding": { "prefix_mismatch_behavior": "drop_block" } }),
    );
    // As deep as a change needs: the default thinks long before every tool
    // call, and a request makes dozens.
    call.insert("output_config".to_string(), json!({ "effort": EFFORT }));
    // Each call repeats the conversation so far: it is read from the cache.
    call.insert("cache_control".to_string(), json!({ "type": "ephemeral" }));
    let asked_tokens = asked
        .get("max_tokens")
        .and_then(Value::as_u64)
        .map_or(MAX_TOKENS, |asked| asked.min(MAX_TOKENS));

    let provider_reads = provider_tools.max_usage();
    let reading = CodingUsage {
        cache_creation_input_tokens: Some(
            Value::Object(call.clone()).to_string().len() as u64 / ESTIMATED_BYTES_PER_TOKEN
                + provider_reads.cache_creation_input_tokens.unwrap_or(0),
        ),
        ..provider_reads
    };
    let reserving = |unreserved: u64| {
        let max_tokens = asked_tokens.min(CODING.most_output_for(unreserved, &reading));
        if max_tokens < MIN_TOKENS {
            return Err(Refusal::TooFewCredits);
        }
        let at_most = CodingUsage {
            output_tokens: max_tokens,
            ..reading
        };
        Ok((CODING.credits_for(&at_most), max_tokens))
    };
    let (payer, max_tokens) = match state
        .authorize_call_and_reserve_credits(session(&headers), reserving)
        .await?
    {
        Some((payer, max_tokens)) => (Some(payer), max_tokens),
        None => (None, asked_tokens),
    };
    call.insert("max_tokens".to_string(), max_tokens.into());

    let asked_at = Instant::now();
    // A phone that hangs up before the provider answers drops this, which
    // hangs up on the provider: nothing came back, and nothing is charged.
    let coding = &state.config.coding;
    let sending = state
        .http
        .post(format!("{}/v1/messages", coding.api_url))
        .header("x-api-key", coding.api_key.as_deref().unwrap_or_default())
        .header("anthropic-version", ANTHROPIC_VERSION)
        .header("anthropic-beta", THINKING_BINDING_BETA)
        .json(&call)
        .send();
    let answer = match tokio::time::timeout(FIRST_ANSWER_TIMEOUT, sending).await {
        Ok(Ok(answer)) => answer,
        // Unconnected, it read nothing.
        Ok(Err(why)) if why.is_connect() => {
            tracing::warn!("the coding model could not be reached: {why}");
            return Err(Refusal::CodingModelUnreachable);
        }
        // Past that it may have read and written, and billed for it,
        // without the answer coming back.
        unanswered => {
            tracing::warn!("the coding model did not answer: {unanswered:?}");
            charge(payer, Cost::AllThatWasReserved).await;
            return Err(Refusal::CodingModelUnreachable);
        }
    };
    let status = StatusCode::from_u16(answer.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    // What the provider refuses the gateway for is not the phone's doing:
    // from here these would mean it is signed out, or has no plan.
    if matches!(status.as_u16(), 401..=403) {
        tracing::error!(%status, "the coding model refused the gateway itself");
        return Err(Refusal::CodingModelRefusesTheGateway);
    }
    if !status.is_success() {
        // The provider bills for no call it refuses.
        tracing::warn!(%status, "the coding model refused a call");
        let body = answer.bytes().await.unwrap_or_default();
        return Ok((status, [(header::CONTENT_TYPE, "application/json")], body).into_response());
    }

    let (relaying, mut relayed) = mpsc::channel::<Result<Bytes, Infallible>>(32);
    // Its own task, so that the charge is made however the phone leaves.
    tokio::spawn(async move {
        let mut payer = payer;
        let mut events = answer.bytes_stream();
        let mut read = StreamedUsage::default();
        // Until then it thinks: what it writes of its thinking is left out.
        let mut writing_after = None;
        loop {
            let next = tokio::select! {
                () = relaying.closed() => break,
                next = tokio::time::timeout(SILENT_STREAM_TIMEOUT, events.next()) => next,
            };
            let Ok(Some(Ok(bytes))) = next else { break };
            read.read(&bytes);
            if read.writing {
                writing_after.get_or_insert_with(|| asked_at.elapsed());
            }
            // Before its end goes out: whoever reads an answer to its end
            // then sees what is left after it.
            if read.ended {
                charge(payer.take(), read.cost()).await;
            }
            if relaying.send(Ok(bytes)).await.is_err() {
                break;
            }
        }
        // Leaving the rest unread hangs up on the provider, which stops
        // writing.
        drop(events);
        // The phone sent a conversation other than the one the model
        // thought in: the model went on without that reasoning.
        if !read.dropped_thinking.is_empty() {
            let dropped = Value::Array(read.dropped_thinking.clone());
            tracing::warn!(%dropped, "the coding model's earlier thinking was left out");
        }
        read.log(asked_at.elapsed(), writing_after);
        charge(payer, read.cost()).await;
    });
    let body = Body::from_stream(futures_util::stream::poll_fn(move |cx| {
        relayed.poll_recv(cx)
    }));
    let headers = [
        (header::CONTENT_TYPE, "text/event-stream"),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    Ok((headers, body).into_response())
}

/// What a streamed answer says it used, read as it goes by: `message_start`
/// says what it read, `message_delta` what it wrote, `message_stop` that it
/// ended.
#[derive(Default)]
struct StreamedUsage {
    unended_line: Vec<u8>,
    usage: Option<CodingUsage>,
    written_bytes: u64,
    /// It has begun writing words or a tool's input, past its thinking.
    writing: bool,
    /// The tools it called, by name, in order.
    called: Vec<String>,
    stop_reason: Option<String>,
    ended: bool,
    /// What Anthropic says it left out of the call, as `message_start`
    /// says it, or `message_delta` when that one does not.
    dropped_thinking: Vec<Value>,
    told_what_was_dropped: bool,
}

impl StreamedUsage {
    fn read(&mut self, bytes: &[u8]) {
        self.unended_line.extend_from_slice(bytes);
        while let Some(end) = self.unended_line.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.unended_line.drain(..=end).collect();
            let data = line.strip_prefix(b"data:");
            if let Some(event) = data.and_then(|data| serde_json::from_slice(data).ok()) {
                self.event(&event);
            }
        }
    }

    fn event(&mut self, event: &Value) {
        match event["type"].as_str() {
            Some("message_start") => {
                self.usage = serde_json::from_value(event["message"]["usage"].clone()).ok();
                self.note_dropped_thinking(&event["message"]["input_transformations"]);
            }
            // Its counts are the call's so far, not what was added.
            Some("message_delta") => {
                self.note_dropped_thinking(&event["input_transformations"]);
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    self.stop_reason = Some(reason.to_string());
                }
                let Some(usage) = &mut self.usage else { return };
                let reported = |field: &str| event["usage"][field].as_u64();
                usage.output_tokens = reported("output_tokens").unwrap_or(usage.output_tokens);
                usage.input_tokens = reported("input_tokens").unwrap_or(usage.input_tokens);
                if let Some(tokens) = reported("cache_creation_input_tokens") {
                    usage.cache_creation_input_tokens = Some(tokens);
                }
                if let Some(tokens) = reported("cache_read_input_tokens") {
                    usage.cache_read_input_tokens = Some(tokens);
                }
                let searches = event["usage"]["server_tool_use"]["web_search_requests"].as_u64();
                if let Some(searches) = searches {
                    usage.server_tool_use.web_search_requests = searches;
                }
            }
            Some("content_block_start") => {
                let block = &event["content_block"];
                if matches!(block["type"].as_str(), Some("tool_use" | "server_tool_use"))
                    && let Some(name) = block["name"].as_str()
                {
                    self.called.push(name.to_string());
                }
            }
            Some("content_block_delta") => {
                for field in ["text", "partial_json", "thinking"] {
                    if let Some(written) = event["delta"][field].as_str() {
                        self.written_bytes += written.len() as u64;
                        if field != "thinking" && !written.is_empty() {
                            self.writing = true;
                        }
                    }
                }
            }
            Some("message_stop") => self.ended = true,
            _ => {}
        }
    }

    fn note_dropped_thinking(&mut self, transformations: &Value) {
        let Some(transformations) = transformations.as_array() else {
            return;
        };
        if !self.told_what_was_dropped {
            self.told_what_was_dropped = true;
            self.dropped_thinking = transformations.clone();
        }
    }

    /// One line for each call, to see where a request's time goes: how long
    /// it thought before writing, how long it took, and whether what it
    /// read again came from the cache.
    fn log(&self, took: Duration, writing_after: Option<Duration>) {
        let usage = self.usage.unwrap_or_default();
        tracing::info!(
            took_ms = took.as_millis() as u64,
            thought_ms = writing_after.map(|after| after.as_millis() as u64),
            stop_reason = self.stop_reason.as_deref().unwrap_or("none"),
            ended = self.ended,
            called = %self.called.join(","),
            input_tokens = usage.input_tokens,
            cache_read_tokens = usage.cache_read_input_tokens.unwrap_or(0),
            cache_written_tokens = usage.cache_creation_input_tokens.unwrap_or(0),
            output_tokens = usage.output_tokens,
            "a coding call ended"
        );
    }

    fn cost(&self) -> Cost {
        match self.usage {
            // It may have read and written without a word of it coming back.
            None => Cost::AllThatWasReserved,
            Some(usage) if self.ended => Cost::Used(usage),
            // Cut off before it said all it wrote: about what came back.
            Some(usage) => Cost::Used(CodingUsage {
                output_tokens: usage
                    .output_tokens
                    .max(self.written_bytes.div_ceil(ESTIMATED_BYTES_PER_TOKEN)),
                ..usage
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(events: &[Value]) -> StreamedUsage {
        let mut read = StreamedUsage::default();
        for event in events {
            read.read(format!("event: x\ndata: {event}\n\n").as_bytes());
        }
        read
    }

    #[test]
    fn what_anthropic_left_out_of_a_call_is_read_once() {
        let dropped = json!({
            "type": "thinking_dropped",
            "path": "messages.11.content.1",
            "reason": "prefix_binding_mismatch",
        });
        let told = read(&[
            json!({ "type": "message_start", "message": {
                "usage": { "input_tokens": 10, "output_tokens": 1 },
                "input_transformations": [dropped],
            }}),
            json!({ "type": "message_delta", "usage": { "output_tokens": 5 },
                "input_transformations": [dropped] }),
        ]);
        assert_eq!(told.dropped_thinking, vec![dropped]);

        let nothing_left_out = read(&[json!({ "type": "message_start", "message": {
            "usage": { "input_tokens": 10, "output_tokens": 1 },
            "input_transformations": [],
        }})]);
        assert!(nothing_left_out.dropped_thinking.is_empty());
    }
}

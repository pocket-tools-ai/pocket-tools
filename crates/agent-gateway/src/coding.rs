use std::time::Duration;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{
    AppState,
    models::{CODING, CodingUsage},
    refusal::Refusal,
    session,
};

/// What a phone may say in a call. The rest is the gateway's to say (which
/// model, with what key) or nobody's (streaming, server-side tools).
const RELAYED: [&str; 4] = ["system", "messages", "tools", "tool_choice"];
/// The `anthropic-version` whose answers the app reads.
const ANTHROPIC_VERSION: &str = "2023-06-01";
/// The most one message of the model may weigh, whatever a phone asks.
const MAX_TOKENS: u64 = 32_000;
/// Fewer than this is not worth a call: a short answer, or one small file.
const MIN_TOKENS: u64 = 1_000;
// What a call reads is only known once the model has read it. Before, it
// is guessed from its size at about what English and code take a token,
// and priced as written to the cache, the dearest way to read.
const BYTES_A_TOKEN: u64 = 4;
const PATIENCE: Duration = Duration::from_secs(300);

/// Whether every tool offered is one the phone runs itself: a name, a
/// description and a schema. The provider's own tools, which it runs and
/// bills for (searching the web, running code), have a `type`.
fn own_tools(tools: &Value) -> bool {
    let own = |tool: &Value| {
        tool.get("input_schema").is_some() && tool.get("type").is_none_or(|kind| kind == "custom")
    };
    tools.as_array().is_some_and(|tools| tools.iter().all(own))
}

/// What one call is charged once it ends.
enum Cost {
    Nothing,
    Used(CodingUsage),
    /// What it was let in for: the model may have read and written that
    /// much, and did not say.
    AtMost,
}

#[derive(Deserialize)]
struct Answered {
    usage: CodingUsage,
}

/// Relays one call to the coding model's Messages API, and its answer back
/// as it came, errors too, for whoever is signed in and holds a plan with
/// credits left; what the answer cost is taken from them. A call goes on
/// if the phone goes away, and is paid for all the same.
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
    if !asked.get("tools").is_none_or(own_tools) {
        return Err(Refusal::ToolsTheProviderRuns);
    }
    let mut call = Map::new();
    for field in RELAYED {
        if let Some(value) = asked.get(field) {
            call.insert(field.to_string(), value.clone());
        }
    }
    call.insert("model".to_string(), CODING.name.into());
    // Each call repeats the conversation so far: it is read from the cache.
    call.insert("cache_control".to_string(), json!({ "type": "ephemeral" }));
    let asked_tokens = asked
        .get("max_tokens")
        .and_then(Value::as_u64)
        .map_or(MAX_TOKENS, |asked| asked.min(MAX_TOKENS));

    let reading = CodingUsage {
        cache_creation_input_tokens: Some(
            Value::Object(call.clone()).to_string().len() as u64 / BYTES_A_TOKEN,
        ),
        ..CodingUsage::default()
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
    let (payer, max_tokens) = match state.admit(session(&headers), reserving).await? {
        Some((payer, max_tokens)) => (Some(payer), max_tokens),
        None => (None, asked_tokens),
    };
    call.insert("max_tokens".to_string(), max_tokens.into());

    // Its own task, so that a phone that goes away does not take the
    // charge with it.
    let made = tokio::spawn(async move {
        let (answered, cost) = relay(&state, &call).await;
        if let Some(payer) = payer {
            let credits = match cost {
                Cost::Nothing => 0,
                Cost::Used(usage) => CODING.credits_for(&usage),
                Cost::AtMost => payer.reserved(),
            };
            payer.charge(credits).await;
        }
        answered
    });
    made.await
        .unwrap_or_else(|panicked| std::panic::resume_unwind(panicked.into_panic()))
}

async fn relay(state: &AppState, call: &Map<String, Value>) -> (Result<Response, Refusal>, Cost) {
    let coding = &state.config.coding;
    let sent = state
        .http
        .post(format!("{}/v1/messages", coding.api_url))
        .header("x-api-key", coding.api_key.as_deref().unwrap_or_default())
        .header("anthropic-version", ANTHROPIC_VERSION)
        .timeout(PATIENCE)
        .json(call)
        .send()
        .await;
    let answer = match sent {
        Ok(answer) => answer,
        Err(why) => {
            tracing::warn!("the coding model could not be reached: {why}");
            // Unconnected, it read nothing. Past that it may have read and
            // written, and billed for it, without the answer coming back.
            let cost = if why.is_connect() {
                Cost::Nothing
            } else {
                Cost::AtMost
            };
            return (Err(Refusal::CodingModelUnreachable), cost);
        }
    };
    let status = StatusCode::from_u16(answer.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    // What the provider refuses the gateway for is not the phone's doing:
    // from here these would mean it is signed out, or has no plan.
    if matches!(status.as_u16(), 401..=403) {
        tracing::error!(%status, "the coding model refused the gateway itself");
        return (Err(Refusal::CodingModelRefusesTheGateway), Cost::Nothing);
    }
    let body = match answer.bytes().await {
        Ok(body) => body,
        Err(why) => {
            tracing::warn!("the coding model's answer broke off: {why}");
            return (Err(Refusal::CodingModelUnreachable), Cost::AtMost);
        }
    };
    let cost = if status.is_success() {
        match serde_json::from_slice::<Answered>(&body) {
            Ok(answered) => Cost::Used(answered.usage),
            Err(why) => {
                tracing::warn!("the coding model answered without its usage: {why}");
                Cost::AtMost
            }
        }
    } else {
        // The provider bills for no call it refuses.
        tracing::warn!(%status, "the coding model refused a call");
        Cost::Nothing
    };
    let answered = (status, [(header::CONTENT_TYPE, "application/json")], body);
    (Ok(answered.into_response()), cost)
}

use std::time::Duration;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Map, Value, json};

use crate::{ApiError, AppState, prices::CODING_PRICES, session};

/// The model that edits tools. It changes here, without a new app.
const MODEL: &str = "claude-sonnet-5-5";
/// What a phone may say in a call. The rest is the gateway's to say (which
/// model, with what key) or nobody's (streaming, server-side tools).
const RELAYED: [&str; 4] = ["system", "messages", "tools", "tool_choice"];
/// The `anthropic-version` whose answers the app reads.
const ANTHROPIC_VERSION: &str = "2023-06-01";
/// The most one message of the model may weigh, whatever a phone asks.
const MAX_TOKENS: u64 = 32_000;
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

/// Relays one call to the coding model's Messages API, and its answer back
/// as it came, errors too, for whoever is signed in and holds a plan with
/// credits left; what the answer cost is taken from them. If the phone goes away, so does
/// the call.
pub(crate) async fn messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(asked): Json<Value>,
) -> Result<Response, ApiError> {
    let coding = &state.config.coding;
    let Some(api_key) = &coding.api_key else {
        return Err(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "the coding model is not set up on this gateway".to_string(),
        ));
    };
    let Value::Object(asked) = asked else {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "a call is a JSON object".to_string(),
        ));
    };
    if !asked.get("tools").is_none_or(own_tools) {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "only tools the phone runs itself can be offered to the model".to_string(),
        ));
    }
    let payer = state.payer(session(&headers), "coding").await?;
    let mut call = Map::new();
    for field in RELAYED {
        if let Some(value) = asked.get(field) {
            call.insert(field.to_string(), value.clone());
        }
    }
    let max_tokens = asked
        .get("max_tokens")
        .and_then(Value::as_u64)
        .map_or(MAX_TOKENS, |asked| asked.min(MAX_TOKENS));
    call.insert("max_tokens".to_string(), max_tokens.into());
    call.insert("model".to_string(), MODEL.into());
    // Each call repeats the conversation so far: it is read from the cache.
    call.insert("cache_control".to_string(), json!({ "type": "ephemeral" }));

    let unreachable = |error: reqwest::Error| {
        tracing::warn!("the coding model could not be reached: {error}");
        ApiError(
            StatusCode::BAD_GATEWAY,
            "the coding model could not be reached".to_string(),
        )
    };
    let answer = state
        .http
        .post(format!("{}/v1/messages", coding.api_url))
        .header("x-api-key", api_key)
        .header("anthropic-version", ANTHROPIC_VERSION)
        .timeout(PATIENCE)
        .json(&call)
        .send()
        .await
        .map_err(unreachable)?;
    let status = StatusCode::from_u16(answer.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    // What the provider refuses the gateway for is not the phone's doing:
    // from here these would mean it is signed out, or has no plan.
    if matches!(status.as_u16(), 401..=403) {
        tracing::error!(%status, "the coding model refused the gateway itself");
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "the coding model is not set up right on this gateway".to_string(),
        ));
    }
    let body = answer.bytes().await.map_err(unreachable)?;
    if status.is_success() {
        if let Some(payer) = &payer {
            let answer = serde_json::from_slice(&body).unwrap_or_default();
            payer.charge(CODING_PRICES.of(&answer)).await;
        }
    } else {
        tracing::warn!(%status, "the coding model refused a call");
    }
    Ok((status, [(header::CONTENT_TYPE, "application/json")], body).into_response())
}

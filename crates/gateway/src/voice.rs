use std::time::Duration;

use axum::{Json, extract::State, http::StatusCode};
use chrono::{SecondsFormat, Utc};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{ApiError, AppState};

/// How long a phone has to start its session with a token.
const TO_START: Duration = Duration::from_secs(60);
/// How long the session it started may go on.
const TO_TALK: Duration = Duration::from_secs(30 * 60);
const PATIENCE: Duration = Duration::from_secs(10);

/// What a phone needs to talk to the voice model directly: which provider
/// it is, so the app picks the code that speaks to it, where its socket
/// is, and a token that starts one session there.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VoiceSession {
    provider: &'static str,
    url: String,
    token: String,
    model: String,
}

fn at(from_now: Duration) -> String {
    (Utc::now() + from_now).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// Mints a token for one session with the voice model the gateway picks.
/// The key never leaves; the audio never comes here.
pub(crate) async fn session(State(state): State<AppState>) -> Result<Json<VoiceSession>, ApiError> {
    let voice = &state.config.voice;
    let Some(api_key) = &voice.api_key else {
        return Err(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "voice is not set up on this gateway".to_string(),
        ));
    };
    let failed = |why: String| {
        tracing::warn!("no voice token: {why}");
        ApiError(
            StatusCode::BAD_GATEWAY,
            "the voice model gave no session".to_string(),
        )
    };
    let asked = json!({
        "uses": 1,
        "newSessionExpireTime": at(TO_START),
        "expireTime": at(TO_TALK),
        // The token is good for this model and no other.
        "liveConnectConstraints": { "model": format!("models/{}", voice.model) },
    });
    let answer = state
        .http
        .post(format!(
            "{}/{}/auth_tokens",
            voice.api_url, voice.api_version
        ))
        .header("x-goog-api-key", api_key)
        .timeout(PATIENCE)
        .json(&asked)
        .send()
        .await
        .map_err(|error| failed(error.to_string()))?;
    let status = answer.status();
    let body = answer
        .text()
        .await
        .map_err(|error| failed(error.to_string()))?;
    if !status.is_success() {
        return Err(failed(format!("{status}: {body}")));
    }
    let token = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|minted| minted.get("name")?.as_str().map(str::to_string))
        .ok_or_else(|| failed(format!("an answer without a token: {body}")))?;
    // The same host, as a socket.
    let socket = voice.api_url.replacen("http", "ws", 1);
    Ok(Json(VoiceSession {
        provider: "gemini-live",
        url: format!(
            "{socket}/ws/google.ai.generativelanguage.{}.GenerativeService.BidiGenerateContentConstrained",
            voice.api_version
        ),
        token,
        model: voice.model.clone(),
    }))
}

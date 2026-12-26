//! The phone talks to the voice agent at ElevenLabs itself, on a URL signed with the
//! gateway's key for that one talk. ElevenLabs says what the talk cost once it is over.

use std::time::{Duration, UNIX_EPOCH};

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::{Instant, interval_at};

use crate::{
    AppState, VoiceApi, credits::Payer, error::Error, models::credits_for_dollars,
    refusal::Refusal, session,
};

const SIGNED_URL_LIFETIME_SECONDS: u64 = 15 * 60;
/// The agent's `max_duration_seconds`, which `scripts/voice-agent.mts` sets.
const LONGEST_TALK_SECONDS: u64 = 1800;
/// For ElevenLabs to work out what a talk that ended cost.
const COST_REPORT_MARGIN_SECONDS: u64 = 15 * 60;
/// Past this the talk can't still be going on, nor its cost be on its way.
const TALK_CHARGING_DEADLINE: Duration = Duration::from_secs(
    SIGNED_URL_LIFETIME_SECONDS + LONGEST_TALK_SECONDS + COST_REPORT_MARGIN_SECONDS,
);

#[derive(Deserialize)]
struct SignedUrl {
    signed_url: String,
}

#[derive(Deserialize)]
struct Talk {
    status: String,
    #[serde(default)]
    metadata: TalkMetadata,
}

#[derive(Deserialize, Default)]
struct TalkMetadata {
    cost_fiat: Option<f64>,
    call_duration_secs: Option<u64>,
}

struct EndedTalk {
    dollars: f64,
    seconds: Option<u64>,
}

/// Answers what TanStack AI calls a realtime token, which the phone hands its ElevenLabs
/// adapter as it is.
pub(crate) async fn talk(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, Refusal> {
    let voice = &state.config.voice;
    let (Some(_), Some(agent_id)) = (&voice.api.api_key, &voice.agent_id) else {
        return Err(Refusal::VoiceNotSetUp);
    };
    // A talk is paid once it is over: it reserves nothing, but begins only on credits no
    // call has reserved.
    let unreserved = |credits: u64| match credits {
        0 => Err(Refusal::TooFewCredits),
        _ => Ok((0, ())),
    };
    let payer = state
        .authorize_call_and_reserve_credits(session(&headers), unreserved)
        .await?
        .map(|(payer, ())| payer);
    let (signed_url, talk_id) = sign_url(&state.http, voice, agent_id)
        .await
        .map_err(|why| {
            tracing::warn!("ElevenLabs signed no URL for a talk: {why}");
            Refusal::VoiceModelUnreachable
        })?;
    if let Some(payer) = payer {
        tokio::spawn(charge_once_over(
            state.http.clone(),
            voice.clone(),
            talk_id,
            payer,
        ));
    }
    let expires_at =
        UNIX_EPOCH.elapsed().unwrap_or_default() + Duration::from_secs(SIGNED_URL_LIFETIME_SECONDS);
    Ok(Json(json!({
        "provider": "elevenlabs",
        "token": signed_url,
        "expiresAt": expires_at.as_millis() as u64,
        "config": { "providerOptions": { "agentId": agent_id } },
    })))
}

/// Also returns the talk's id, by which ElevenLabs says what it cost.
async fn sign_url(
    http: &reqwest::Client,
    voice: &VoiceApi,
    agent_id: &str,
) -> Result<(String, String), Error> {
    let signed: SignedUrl = http
        .get(format!(
            "{}/v1/convai/conversation/get-signed-url",
            voice.api.api_url
        ))
        .query(&[("agent_id", agent_id), ("include_conversation_id", "true")])
        .header(
            "xi-api-key",
            voice.api.api_key.as_deref().unwrap_or_default(),
        )
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let url = reqwest::Url::parse(&signed.signed_url).map_err(|_| Error::SignedUrlNamesNoTalk)?;
    let talk_id = url
        .query_pairs()
        .find(|(name, _)| name == "conversation_id")
        .map(|(_, id)| id.into_owned())
        .ok_or(Error::SignedUrlNamesNoTalk)?;
    Ok((signed.signed_url, talk_id))
}

/// In memory: a restart leaves a talk under way unpaid.
async fn charge_once_over(http: reqwest::Client, voice: VoiceApi, talk_id: String, payer: Payer) {
    let following = async {
        let every = voice.charged_every;
        let mut asking = interval_at(Instant::now() + every, every);
        loop {
            asking.tick().await;
            match ended_talk(&http, &voice, &talk_id).await {
                Ok(Some(ended)) => return ended,
                Ok(None) => {}
                Err(why) => tracing::info!("ElevenLabs did not say how a talk goes: {why}"),
            }
        }
    };
    let Ok(ended) = tokio::time::timeout(TALK_CHARGING_DEADLINE, following).await else {
        tracing::warn!(
            talk_id,
            "ElevenLabs never said what a talk cost: it goes unpaid"
        );
        return;
    };
    let credits = credits_for_dollars(ended.dollars);
    payer.charge(credits).await;
    tracing::info!(seconds = ended.seconds, credits, "a talk ended");
}

/// `None` while it may still go on, or before it began.
async fn ended_talk(
    http: &reqwest::Client,
    voice: &VoiceApi,
    talk_id: &str,
) -> Result<Option<EndedTalk>, Error> {
    let answer = http
        .get(format!(
            "{}/v1/convai/conversations/{talk_id}",
            voice.api.api_url
        ))
        .header(
            "xi-api-key",
            voice.api.api_key.as_deref().unwrap_or_default(),
        )
        .send()
        .await?;
    if answer.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let talk: Talk = answer.error_for_status()?.json().await?;
    let over = matches!(talk.status.as_str(), "done" | "failed");
    Ok(talk
        .metadata
        .cost_fiat
        .filter(|_| over)
        .map(|dollars| EndedTalk {
            dollars,
            seconds: talk.metadata.call_duration_secs,
        }))
}

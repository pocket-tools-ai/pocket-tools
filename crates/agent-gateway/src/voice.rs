//! The talk goes through the gateway so that it can measure what the talk costs.

use std::time::Duration;

use axum::{
    extract::{
        State, WebSocketUpgrade,
        ws::{CloseFrame, Message as ToPhone, WebSocket},
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, de::IgnoredAny};
use serde_json::{Map, Value, json};
use tokio::{
    net::TcpStream,
    sync::mpsc,
    time::{Instant, interval_at},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{self, Message as ToModel, client::IntoClientRequest},
};

use crate::{
    AppState, VoiceApi,
    credits::{Charged, Payer},
    models::VOICE_MODEL,
    refusal::Refusal,
    talk_meter::TalkMeter,
};

/// The longest ElevenLabs allows; unasked, it ends a talk after ten minutes.
const MAX_TALK_SECONDS: u64 = 7200;
const TALK_START_TIMEOUT: Duration = Duration::from_secs(15);
const TALK_CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
const PHONE_SEND_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

const MODEL_LEFT_CLOSE_CODE: u16 = 1000;
/// A refused talk closes with the refusal's HTTP status, past the codes the WebSocket
/// protocol keeps for itself.
const REFUSAL_CLOSE_CODES_START: u16 = 4000;

/// A close code and why.
type TalkEnd = (u16, String);

fn refused(refusal: Refusal) -> TalkEnd {
    let code = REFUSAL_CLOSE_CODES_START + refusal.status().as_u16();
    (code, refusal.message().to_string())
}

pub(crate) async fn live(
    State(state): State<AppState>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Refusal> {
    if state.config.voice.api.api_key.is_none() {
        return Err(Refusal::VoiceNotSetUp);
    }
    let upgrade = upgrade.max_message_size(MAX_MESSAGE_BYTES);
    Ok(upgrade.on_upgrade(async move |mut phone| {
        if let Err((code, why)) = talk(&state, &mut phone).await {
            let reason = why.into();
            let _ = phone
                .send(ToPhone::Close(Some(CloseFrame { code, reason })))
                .await;
            // A socket dropped with something unread is cut off, and the phone may never hear why:
            // it is listened to until it has closed too.
            let closed = async { while let Some(Ok(_)) = phone.recv().await {} };
            let _ = tokio::time::timeout(TALK_CLOSE_TIMEOUT, closed).await;
        }
    }))
}

async fn next_json_from_phone(phone: &mut WebSocket) -> Result<Value, TalkEnd> {
    let next = tokio::time::timeout(TALK_START_TIMEOUT, phone.recv()).await;
    let Ok(Some(Ok(ToPhone::Text(text)))) = next else {
        return Err(refused(Refusal::TalkDidNotBegin));
    };
    serde_json::from_str(&text).map_err(|_| refused(Refusal::TalkDidNotBegin))
}

fn first_session_update(mut asked: Value, voice: &VoiceApi) -> Result<Value, Refusal> {
    if asked["type"] != "session.update" {
        return Err(Refusal::TalkDidNotBegin);
    }
    let session = object_in(&mut asked, "session")?;
    // What the provider would run, it could bill for apart.
    let tools = session.get("tools").and_then(Value::as_array);
    if tools.is_some_and(|tools| tools.iter().any(|tool| tool["type"] != "function")) {
        return Err(Refusal::ToolsTheProviderRuns);
    }
    session.insert("model".to_string(), VOICE_MODEL.name.into());
    // Text would be charged apart, and is not counted here.
    session.insert("output_modalities".to_string(), json!(["audio"]));
    session.insert("max_duration_seconds".to_string(), MAX_TALK_SECONDS.into());
    if let Some(name) = &voice.voice_name {
        let audio = object_in(&mut asked["session"], "audio")?;
        let output = audio.get_mut("output").and_then(Value::as_object_mut);
        let output = output.ok_or(Refusal::TalkDidNotBegin)?;
        output.insert("voice".to_string(), name.as_str().into());
    }
    Ok(asked)
}

fn object_in<'a>(value: &'a mut Value, field: &str) -> Result<&'a mut Map<String, Value>, Refusal> {
    let object = value.get_mut(field).and_then(Value::as_object_mut);
    object.ok_or(Refusal::TalkDidNotBegin)
}

#[derive(Deserialize)]
struct PhoneEvent {
    r#type: String,
    response: Option<IgnoredAny>,
}

const SOUND_EVENT: &str = "input_audio_buffer.append";

/// Another `session.update`, or a response with settings of its own, could ask for a dearer
/// model or for tools the provider runs.
fn parse_allowed_phone_event(said: &str) -> Result<PhoneEvent, Refusal> {
    let event: PhoneEvent = serde_json::from_str(said).map_err(|_| Refusal::NotSaidInATalk)?;
    let may_be_said = matches!(
        event.r#type.as_str(),
        SOUND_EVENT
            | "input_audio_buffer.clear"
            | "conversation.item.create"
            | "response.create"
            | "response.cancel"
    );
    if !may_be_said || event.response.is_some() {
        return Err(Refusal::NotSaidInATalk);
    }
    Ok(event)
}

/// The session comes in a message, since a socket in a webview can send no header.
async fn talk(state: &AppState, phone: &mut WebSocket) -> Result<(), TalkEnd> {
    let voice = &state.config.voice;

    let who = next_json_from_phone(phone).await?;
    // A talk is paid as it goes on: it reserves nothing, but begins only on credits no
    // call has reserved.
    let unreserved = |credits: u64| match credits {
        0 => Err(Refusal::TooFewCredits),
        _ => Ok((0, ())),
    };
    let payer = state
        .authorize_call_and_reserve_credits(who["session"].as_str(), unreserved)
        .await
        .map_err(refused)?
        .map(|(payer, ())| payer);
    let asked = next_json_from_phone(phone).await?;
    let session_update = first_session_update(asked, voice)
        .map_err(refused)?
        .to_string();

    let mut model = connect_to_voice_model(voice)
        .await
        .map_err(voice_model_unreachable)?;
    let mut meter = TalkMeter::start();
    meter.add_to_conversation(&session_update);
    let (costs, ended) = spawn_talk_charging(payer);
    let began = model.send(ToModel::text(session_update)).await;
    let end = match began {
        Ok(()) => {
            let charging_interval = voice.charged_every;
            pass_along(
                phone,
                &mut model,
                &mut meter,
                charging_interval,
                &costs,
                ended,
            )
            .await
        }
        Err(why) => Err(voice_model_unreachable(why)),
    };
    // However it ended, the model is hung up on: it charges for as long as it is
    // connected.
    let _ = costs.send(meter.take_uncharged_credits());
    let _ = tokio::time::timeout(TALK_CLOSE_TIMEOUT, model.close(None)).await;
    let usage = meter.usage();
    tracing::info!(
        seconds = usage.connected.as_secs(),
        estimated_input_tokens = usage.input_tokens,
        estimated_output_tokens = usage.output_tokens,
        credits = VOICE_MODEL.credits_for(&usage),
        "a talk ended"
    );
    end
}

fn voice_model_unreachable(why: tungstenite::Error) -> TalkEnd {
    tracing::warn!("no talk with the voice model: {why}");
    refused(Refusal::VoiceModelUnreachable)
}

async fn pass_along(
    phone: &mut WebSocket,
    model: &mut VoiceModelSocket,
    meter: &mut TalkMeter,
    charging_interval: Duration,
    costs: &mpsc::UnboundedSender<u64>,
    mut ended: mpsc::Receiver<TalkEnd>,
) -> Result<(), TalkEnd> {
    let mut charging = interval_at(Instant::now() + charging_interval, charging_interval);
    loop {
        tokio::select! {
            Some(ended) = ended.recv() => return Err(ended),
            _ = charging.tick() => {
                let _ = costs.send(meter.take_uncharged_credits());
            }
            said = phone.recv() => match said {
                Some(Ok(ToPhone::Text(text))) => {
                    let event = parse_allowed_phone_event(&text).map_err(refused)?;
                    if event.r#type != SOUND_EVENT {
                        meter.add_to_conversation(&text);
                    }
                    model.send(ToModel::text(text.as_str())).await.map_err(voice_model_unreachable)?;
                }
                Some(Ok(ToPhone::Binary(_))) => return Err(refused(Refusal::NotSaidInATalk)),
                Some(Ok(ToPhone::Ping(_) | ToPhone::Pong(_))) => {}
                _ => return Ok(()),
            },
            heard = model.next() => match heard {
                Some(Ok(ToModel::Text(text))) => {
                    meter.model_sent(&text);
                    // A phone that lost its network takes no more, and would go on paying.
                    let telling = phone.send(ToPhone::Text(text.as_str().into()));
                    if !matches!(tokio::time::timeout(PHONE_SEND_TIMEOUT, telling).await, Ok(Ok(()))) {
                        return Ok(());
                    }
                }
                Some(Ok(ToModel::Close(Some(why)))) => {
                    return Err(talk_end_from_model_close(why.code.into(), &why.reason));
                }
                Some(Ok(ToModel::Close(None)) | Err(_)) | None => {
                    return Err((MODEL_LEFT_CLOSE_CODE, String::new()));
                }
                Some(Ok(_)) => {}
            },
        }
    }
}

/// ElevenLabs refuses the gateway's key with a code the phone would take for a refusal of the
/// gateway's own.
fn talk_end_from_model_close(code: u16, reason: &str) -> TalkEnd {
    if code >= REFUSAL_CLOSE_CODES_START {
        tracing::warn!(code, reason, "the voice model refused a talk");
        return refused(Refusal::VoiceModelUnreachable);
    }
    (code, reason.to_string())
}

/// Apart from the talk, so that sound never waits on RevenueCat. Without a payer nothing ever
/// ends the talk.
fn spawn_talk_charging(
    payer: Option<Payer>,
) -> (mpsc::UnboundedSender<u64>, mpsc::Receiver<TalkEnd>) {
    let (costs, mut owed) = mpsc::unbounded_channel::<u64>();
    let (end, ended) = mpsc::channel(1);
    tokio::spawn(async move {
        let Some(payer) = payer else { return };
        // Until the talk has dropped `costs` and all of it is taken.
        while let Some(mut credits) = owed.recv().await {
            while let Ok(more) = owed.try_recv() {
                credits += more;
            }
            let ending = match payer.charge(credits).await {
                Charged::CreditsLeft => continue,
                Charged::UsedUp => Refusal::Unpaid,
                Charged::NotTaken => Refusal::PlanNotCharged,
            };
            let _ = end.try_send(refused(ending));
        }
    });
    (costs, ended)
}

type VoiceModelSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn connect_to_voice_model(voice: &VoiceApi) -> Result<VoiceModelSocket, tungstenite::Error> {
    let api_url = voice.api.api_url.replacen("http", "ws", 1);
    let mut request = format!("{api_url}/v1/convai/realtime").into_client_request()?;
    let key = voice.api.api_key.as_deref().unwrap_or_default().parse()?;
    request.headers_mut().insert("xi-api-key", key);
    let (model, _) = tokio_tungstenite::connect_async(request).await?;
    Ok(model)
}

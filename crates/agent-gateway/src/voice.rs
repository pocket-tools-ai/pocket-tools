//! The talk with the voice model, Gemini's Live API, goes through here: the
//! phone opens a socket, says whose session it is, and from then on everything is
//! passed along both ways as it comes. Passing it along is how the gateway
//! sees what the talk costs: the model says how many tokens each turn was.

use std::time::Duration;

use axum::{
    extract::{
        State, WebSocketUpgrade,
        ws::{CloseFrame, Message as ToPhone, WebSocket},
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::{net::TcpStream, sync::mpsc};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream,
    tungstenite::{self, Message as ToModel, client::IntoClientRequest},
};

use crate::{
    AppState, ModelApi,
    credits::{Charged, Payer},
    models::VOICE,
    refusal::Refusal,
};

/// The version of the Gemini API the talk runs on.
const API_VERSION: &str = "v1beta";
/// How long a phone has to say whose talk it is and how it wants it.
const TALK_START_TIMEOUT: Duration = Duration::from_secs(15);
/// How long a phone has to close a talk the gateway ended.
const TALK_CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the model is listened to once the phone left, for what the
/// turn it was saying cost.
const LAST_TURN_COST_TIMEOUT: Duration = Duration::from_secs(5);
/// Sound comes in pieces far smaller than this.
const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

/// The code a socket closes with when the model left without saying why.
const MODEL_LEFT_CLOSE_CODE: u16 = 1000;
/// A refused talk closes with the status a refused call answers with, past
/// the codes the WebSocket protocol keeps for itself.
const REFUSAL_CLOSE_CODES_START: u16 = 4000;

/// What the phone is told a talk ended with: a code and why.
type TalkEnd = (u16, String);

fn refused(refusal: Refusal) -> TalkEnd {
    let code = REFUSAL_CLOSE_CODES_START + refusal.status().as_u16();
    (code, refusal.words().to_string())
}

pub(crate) async fn live(
    State(state): State<AppState>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Refusal> {
    if state.config.voice.api_key.is_none() {
        return Err(Refusal::VoiceNotSetUp);
    }
    let upgrade = upgrade.max_message_size(MAX_MESSAGE_BYTES);
    Ok(upgrade.on_upgrade(async move |mut phone| {
        if let Err((code, why)) = talk(&state, &mut phone).await {
            let reason = why.into();
            let _ = phone
                .send(ToPhone::Close(Some(CloseFrame { code, reason })))
                .await;
            // A socket dropped with something of the phone's unread is cut
            // off, and the phone may never hear why: it is listened to
            // until it has closed too.
            let closed = async { while let Some(Ok(_)) = phone.recv().await {} };
            let _ = tokio::time::timeout(TALK_CLOSE_TIMEOUT, closed).await;
        }
    }))
}

/// The next thing a phone says in words, as the JSON it is.
async fn next_json_from_phone(phone: &mut WebSocket) -> Result<Value, TalkEnd> {
    let next = tokio::time::timeout(TALK_START_TIMEOUT, phone.recv()).await;
    let Ok(Some(Ok(ToPhone::Text(text)))) = next else {
        return Err(refused(Refusal::TalkDidNotBegin));
    };
    serde_json::from_str(&text).map_err(|_| refused(Refusal::TalkDidNotBegin))
}

/// A talk begins with two messages of the phone's: `{ "session": … }`,
/// since a socket in a webview can send no header, and the Live API's
/// `setup`, in which the model is the gateway's to say. It lasts until the
/// phone leaves, or ends with what the phone is then told.
async fn talk(state: &AppState, phone: &mut WebSocket) -> Result<(), TalkEnd> {
    let voice = &state.config.voice;

    let who = next_json_from_phone(phone).await?;
    // A talk is paid turn by turn, and ends when the credits do: it
    // reserves nothing, but begins only on credits no call has reserved.
    let unreserved = |credits: u64| match credits {
        0 => Err(Refusal::TooFewCredits),
        _ => Ok((0, ())),
    };
    let payer = state
        .authorize_call_and_reserve_credits(who["session"].as_str(), unreserved)
        .await
        .map_err(refused)?
        .map(|(payer, ())| payer);
    let mut setup = next_json_from_phone(phone).await?;
    let Some(asked) = setup.get_mut("setup").and_then(Value::as_object_mut) else {
        return Err(refused(Refusal::TalkDidNotBegin));
    };
    // Only functions the phone answers itself: what the provider would run,
    // such as searching the web, it would bill for apart from the tokens.
    let own = |tool: &Value| {
        tool.as_object()
            .is_some_and(|tool| tool.keys().all(|kind| kind == "functionDeclarations"))
    };
    if !asked
        .get("tools")
        .and_then(Value::as_array)
        .is_none_or(|tools| tools.iter().all(own))
    {
        return Err(refused(Refusal::ToolsTheProviderRuns));
    }
    asked.insert("model".to_string(), format!("models/{}", VOICE.name).into());

    let no_model = |why: tungstenite::Error| {
        tracing::warn!("no talk with the voice model: {why}");
        refused(Refusal::VoiceModelUnreachable)
    };
    let mut model = connect_to_voice_model(voice).await.map_err(no_model)?;
    model
        .send(ToModel::text(setup.to_string()))
        .await
        .map_err(no_model)?;

    let (turns, mut ended) = charge_turns(payer);
    loop {
        tokio::select! {
            Some(ended) = ended.recv() => return Err(ended),
            said = phone.recv() => match said {
                Some(Ok(ToPhone::Text(text))) => {
                    model.send(ToModel::text(text.as_str())).await.map_err(no_model)?;
                }
                Some(Ok(ToPhone::Binary(bytes))) => {
                    model.send(ToModel::Binary(bytes)).await.map_err(no_model)?;
                }
                Some(Ok(ToPhone::Ping(_) | ToPhone::Pong(_))) => {}
                _ => break,
            },
            heard = model.next() => {
                let (heard, usage) = match heard {
                    Some(Ok(ToModel::Text(text))) => {
                        let usage = usage_in(text.as_bytes());
                        (ToPhone::Text(text.as_str().into()), usage)
                    }
                    Some(Ok(ToModel::Binary(bytes))) => {
                        let usage = usage_in(&bytes);
                        (ToPhone::Binary(bytes), usage)
                    }
                    Some(Ok(ToModel::Ping(_) | ToModel::Pong(_) | ToModel::Frame(_))) => continue,
                    // The model ends a talk that lasted as long as it lets
                    // one: the phone hears why, and starts another.
                    Some(Ok(ToModel::Close(Some(why)))) => {
                        return Err((why.code.into(), why.reason.to_string()));
                    }
                    _ => return Err((MODEL_LEFT_CLOSE_CODE, String::new())),
                };
                if let Some(usage) = usage {
                    let _ = turns.send(VOICE.credits_for(&usage));
                }
                if phone.send(heard).await.is_err() {
                    break;
                }
            },
        }
    }
    // The phone left, perhaps while the model was answering: that turn is
    // paid all the same, once the model says what it cost.
    let last_turn = async {
        while let Some(Ok(heard)) = model.next().await {
            let usage = match &heard {
                ToModel::Text(text) => usage_in(text.as_bytes()),
                ToModel::Binary(bytes) => usage_in(bytes),
                _ => None,
            };
            if let Some(usage) = usage {
                let _ = turns.send(VOICE.credits_for(&usage));
                return;
            }
        }
    };
    let _ = tokio::time::timeout(LAST_TURN_COST_TIMEOUT, last_turn).await;
    Ok(())
}

/// Takes what each turn of a talk cost, as `turns` say it, apart from the
/// talk, so that sound never waits on RevenueCat; turns that came while a
/// charge was under way are taken together. Says why, once, if the talk is
/// to end. Without a payer the talk is free, and nothing ever ends it.
fn charge_turns(payer: Option<Payer>) -> (mpsc::UnboundedSender<u64>, mpsc::Receiver<TalkEnd>) {
    let (turns, mut owed) = mpsc::unbounded_channel::<u64>();
    let (end, ended) = mpsc::channel(1);
    tokio::spawn(async move {
        let Some(payer) = payer else { return };
        // Until the talk is over and every turn of it taken: the turns
        // close once the talk lets go of them.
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
    (turns, ended)
}

/// Opens the Live API's socket, with the gateway's key.
async fn connect_to_voice_model(
    voice: &ModelApi,
) -> Result<WebSocketStream<MaybeTlsStream<TcpStream>>, tungstenite::Error> {
    let socket = format!(
        "{}/ws/google.ai.generativelanguage.{API_VERSION}.GenerativeService.BidiGenerateContent",
        voice.api_url.replacen("http", "ws", 1),
    );
    let mut request = socket.into_client_request()?;
    let key = voice.api_key.as_deref().unwrap_or_default().parse()?;
    request.headers_mut().insert("x-goog-api-key", key);
    let (model, _) = tokio_tungstenite::connect_async(request).await?;
    Ok(model)
}

/// The tokens a message of the model's says were used, if it says.
fn usage_in(message: &[u8]) -> Option<Value> {
    // Most messages are sound, and long: only the ones that count are read.
    let message = std::str::from_utf8(message).ok()?;
    if !message.contains("usageMetadata") {
        return None;
    }
    let mut message: Value = serde_json::from_str(message).ok()?;
    Some(message["usageMetadata"].take()).filter(|usage| usage.is_object())
}

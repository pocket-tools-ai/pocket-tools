mod common;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use agent_gateway::{Config, router};
use axum::{
    Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{CloseFrame, Message as FromModel, WebSocket},
    },
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::get,
};
use common::{Ledger, Provider, Signer, buy, coding_call, payment_config, said, serve, sign_in};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, tungstenite::Message};

/// Stands for ElevenLabs' Realtime API: says the session is as it was asked
/// for, and answers whatever it hears next with a piece of sound. Keeps the
/// key it was called with and what it heard, and says when it was left.
#[derive(Clone, Default)]
struct VoiceModel {
    /// Ends every talk at once with this code.
    refuses_with: Option<u16>,
    key: Arc<Mutex<String>>,
    heard: Arc<Mutex<Vec<Value>>>,
    was_left: Arc<Mutex<bool>>,
}

impl VoiceModel {
    async fn serve(&self) -> String {
        async fn live(
            State(model): State<VoiceModel>,
            headers: HeaderMap,
            upgrade: WebSocketUpgrade,
        ) -> Response {
            *model.key.lock().unwrap() = headers["xi-api-key"].to_str().unwrap().to_string();
            upgrade.on_upgrade(async move |socket| model.talk(socket).await)
        }
        serve(
            Router::new()
                .route("/v1/convai/realtime", get(live))
                .with_state(self.clone()),
        )
        .await
    }

    async fn talk(self, mut socket: WebSocket) {
        if let Some(code) = self.refuses_with {
            let reason = "the key is wrong".into();
            let closed = FromModel::Close(Some(CloseFrame { code, reason }));
            let _ = socket.send(closed).await;
            return;
        }
        while let Some(Ok(FromModel::Text(text))) = socket.recv().await {
            let heard: Value = serde_json::from_str(&text).unwrap();
            let answer = match heard["type"].as_str() {
                Some("session.update") => json!({ "type": "session.updated" }),
                _ => json!({ "type": "response.output_audio.delta", "delta": "AAAA" }),
            };
            self.heard.lock().unwrap().push(heard);
            let answer = FromModel::Text(answer.to_string().into());
            if socket.send(answer).await.is_err() {
                break;
            }
        }
        *self.was_left.lock().unwrap() = true;
    }
}

type Phone = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// The settings of a gateway whose voice model is `model`.
async fn voice_config(model: &VoiceModel) -> Config {
    let mut config = Config::new(None, Some("the-voice-key".to_string()));
    config.voice.api.api_url = model.serve().await;
    config
}

/// What a phone begins a talk with, asking for a model of its own and for a
/// longer talk than any.
fn usual_update() -> Value {
    json!({ "type": "session.update", "session": {
        "type": "realtime",
        "model": "the-dearest",
        "max_duration_seconds": 1_000_000,
        "output_modalities": ["audio", "text"],
        "instructions": "You are the voice of the tool editor.",
        "audio": { "output": { "format": { "type": "audio/pcm" } } },
        "tools": [{ "type": "function", "name": "request_change" }],
    } })
}

/// Begins a talk as a phone does: whose session it is, then what it is
/// like.
async fn begin(gateway: &str, session: Option<&str>, update: Value) -> Phone {
    let live = format!("{gateway}/voice/live").replacen("http", "ws", 1);
    let (mut phone, _) = tokio_tungstenite::connect_async(live).await.unwrap();
    for message in [json!({ "session": session }), update] {
        phone
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }
    phone
}

fn sound(audio: &str) -> Value {
    json!({ "type": "input_audio_buffer.append", "audio": audio })
}

async fn say(phone: &mut Phone, said: Value) {
    phone.send(Message::text(said.to_string())).await.unwrap();
}

/// What the phone hears next, or the code its talk was ended with.
async fn hear(phone: &mut Phone) -> Result<Value, u16> {
    match phone.next().await {
        Some(Ok(Message::Text(text))) => Ok(serde_json::from_str(&text).unwrap()),
        Some(Ok(Message::Close(Some(closed)))) => Err(closed.code.into()),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_talk_is_passed_along_both_ways_with_the_gateways_key_model_and_voice() {
    let model = VoiceModel::default();
    let mut config = voice_config(&model).await;
    config.voice.voice_name = Some("the-voice".to_string());
    let gateway = serve(router(config)).await;

    let mut phone = begin(&gateway, None, usual_update()).await;

    assert_eq!(hear(&mut phone).await.unwrap()["type"], "session.updated");
    say(&mut phone, sound("AQID")).await;
    assert_eq!(hear(&mut phone).await.unwrap()["delta"], "AAAA");

    assert_eq!(*model.key.lock().unwrap(), "the-voice-key");
    // The model, its voice and how long it may talk are the gateway's to
    // say; who the phone is stays here; the rest goes as it is.
    let mut update = usual_update();
    update["session"]["model"] = "eleven_realtime_v1_mini".into();
    update["session"]["max_duration_seconds"] = 7200.into();
    update["session"]["output_modalities"] = json!(["audio"]);
    update["session"]["audio"]["output"]["voice"] = "the-voice".into();
    assert_eq!(*model.heard.lock().unwrap(), [update, sound("AQID")]);
}

#[tokio::test]
async fn a_talk_cannot_be_made_a_dearer_one() {
    let model = VoiceModel::default();
    let mut config = voice_config(&model).await;
    config.other_calls = common::UNHURRIED;
    let gateway = serve(router(config)).await;

    // With tools the provider would run itself, or not begun as one.
    let mut searching = usual_update();
    searching["session"]["tools"] = json!([{ "type": "mcp", "server_url": "https://example.com" }]);
    for beginning in [
        searching,
        sound("AQID"),
        json!({ "type": "session.update" }),
    ] {
        let mut phone = begin(&gateway, None, beginning).await;
        assert_eq!(hear(&mut phone).await, Err(4400));
    }
    assert!(model.heard.lock().unwrap().is_empty());

    // Nor once it goes on.
    let another_kind = json!({ "type": "response.create", "response": { "tools": [] } });
    for said in [usual_update(), another_kind] {
        let mut phone = begin(&gateway, None, usual_update()).await;
        hear(&mut phone).await.unwrap();
        say(&mut phone, said).await;
        assert_eq!(hear(&mut phone).await, Err(4400));
    }
    assert_eq!(model.heard.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_key_the_model_refuses_is_not_the_phones_doing() {
    let model = VoiceModel {
        refuses_with: Some(4001),
        ..VoiceModel::default()
    };
    let gateway = serve(router(voice_config(&model).await)).await;

    let mut phone = begin(&gateway, None, usual_update()).await;

    assert_eq!(hear(&mut phone).await, Err(4502));
}

/// A gateway whose voice model is `model`, for whoever signs in, with their
/// plans' credits in `ledger`. It charges a talk ten times a second.
async fn paying_voice_config(model: &VoiceModel, ledger: &Ledger) -> Config {
    let mut config = voice_config(model).await;
    config.voice.charged_every = Duration::from_millis(100);
    config.payment = Some(payment_config(ledger).await);
    config.other_calls = common::UNHURRIED;
    config
}

fn left(ledger: &Ledger) -> i64 {
    ledger.credits(&ledger.customer()).unwrap()
}

#[tokio::test]
async fn a_talk_is_paid_as_it_goes_on_and_ends_when_the_credits_do() {
    let model = VoiceModel::default();
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(10));
    let gateway = serve(router(paying_voice_config(&model, &ledger).await)).await;

    // Nobody signed in, then nobody's plan: no talk begins, and the model
    // hears nothing.
    let mut phone = begin(&gateway, None, usual_update()).await;
    assert_eq!(hear(&mut phone).await, Err(4401));
    let maria = sign_in(&gateway, &google, "maria").await;
    let mut phone = begin(&gateway, Some(&maria), usual_update()).await;
    // A phone that goes on talking still hears why: the socket is not cut
    // off, which a webview would tell of with a code of its own.
    for _ in 0..50 {
        say(&mut phone, sound(&"AAAA".repeat(8_000))).await;
    }
    assert_eq!(hear(&mut phone).await, Err(4402));
    assert!(phone.next().await.is_none());
    assert!(model.heard.lock().unwrap().is_empty());

    // Ten credits pay for less than a second: the talk ends though nobody
    // says a word.
    buy(&gateway, &maria, "token-1").await;
    let mut phone = begin(&gateway, Some(&maria), usual_update()).await;
    hear(&mut phone).await.unwrap();
    assert_eq!(hear(&mut phone).await, Err(4402));
    assert_eq!(left(&ledger), 0);
}

#[tokio::test]
async fn a_talk_goes_on_while_a_coding_call_holds_back_the_rest_of_the_credits() {
    let model = VoiceModel::default();
    let coding =
        Provider::answering(vec![said(json!([]), 1000, 100)]).slowly(Duration::from_secs(1));
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(1_000));
    let mut config = paying_voice_config(&model, &ledger).await;
    config.coding.api_key = Some("the-secret-key".to_string());
    config.coding.api_url = coding.serve("/v1/messages").await;
    let gateway = serve(router(config)).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;

    let mut phone = begin(&gateway, Some(&maria), usual_update()).await;
    hear(&mut phone).await.unwrap();
    // A change's call, let in for all the credits no call reserved.
    let changing = {
        let (gateway, maria) = (gateway.clone(), maria.clone());
        let asked = json!({ "messages": [{ "role": "user", "content": "Hola" }] });
        tokio::spawn(async move { coding_call(&gateway, Some(&maria), &asked).await })
    };
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert!(left(&ledger) < 1_000, "the talk is charged meanwhile");
    say(&mut phone, sound("AQID")).await;
    hear(&mut phone).await.unwrap();
    assert_eq!(changing.await.unwrap().0, StatusCode::OK);
    say(&mut phone, sound("AQID")).await;
    hear(&mut phone).await.unwrap();
}

#[tokio::test]
async fn when_the_phone_leaves_the_talk_is_paid_and_the_model_hung_up_on() {
    let model = VoiceModel::default();
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(1_000));
    let mut config = paying_voice_config(&model, &ledger).await;
    // Nothing is charged before it ends.
    config.voice.charged_every = Duration::from_secs(3600);
    let gateway = serve(router(config)).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;

    let mut phone = begin(&gateway, Some(&maria), usual_update()).await;
    hear(&mut phone).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(left(&ledger), 1_000);
    phone.close(None).await.unwrap();

    for _ in 0..100 {
        if left(&ledger) < 1_000 && *model.was_left.lock().unwrap() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // A third of a second, at 800 credits a minute.
    let paid = 1_000 - left(&ledger);
    assert!((4..100).contains(&paid), "{paid}");
    assert!(*model.was_left.lock().unwrap());
}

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
        ws::{Message as FromModel, WebSocket},
    },
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::get,
};
use common::{Ledger, Provider, Signer, buy, paying, post_as, said, serve, sign_in};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, tungstenite::Message};

/// Stands for the Live API: says it is set up, and answers whatever it
/// hears next, after `thinks_for`, with a second of sound that cost what
/// `usage` says. Keeps the key it was called with and what it heard.
#[derive(Clone, Default)]
struct VoiceModel {
    usage: Value,
    thinks_for: Duration,
    key: Arc<Mutex<String>>,
    heard: Arc<Mutex<Vec<Value>>>,
}

impl VoiceModel {
    async fn serve(&self) -> String {
        async fn live(
            State(model): State<VoiceModel>,
            headers: HeaderMap,
            upgrade: WebSocketUpgrade,
        ) -> Response {
            *model.key.lock().unwrap() = headers["x-goog-api-key"].to_str().unwrap().to_string();
            upgrade.on_upgrade(async move |socket| model.talk(socket).await)
        }
        let path = "/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
        serve(
            Router::new()
                .route(path, get(live))
                .with_state(self.clone()),
        )
        .await
    }

    async fn talk(self, mut socket: WebSocket) {
        // The Live API sends its JSON in binary frames.
        let say = |message: Value| FromModel::Binary(message.to_string().into());
        while let Some(Ok(FromModel::Text(text))) = socket.recv().await {
            let heard: Value = serde_json::from_str(&text).unwrap();
            let answers = if heard.get("setup").is_some() {
                vec![json!({ "setupComplete": {} })]
            } else {
                let sound =
                    json!({ "inlineData": { "mimeType": "audio/pcm;rate=24000", "data": "AAAA" } });
                vec![
                    json!({ "serverContent": { "modelTurn": { "parts": [sound] } } }),
                    json!({ "serverContent": { "turnComplete": true }, "usageMetadata": self.usage }),
                ]
            };
            let setup = heard.get("setup").is_some();
            self.heard.lock().unwrap().push(heard);
            if !setup {
                tokio::time::sleep(self.thinks_for).await;
            }
            for answer in answers {
                if socket.send(say(answer)).await.is_err() {
                    return;
                }
            }
        }
    }
}

type Phone = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// The settings of a gateway whose voice model is `model`.
async fn voice_config(model: &VoiceModel) -> Config {
    let mut config = Config::new(None, Some("the-voice-key".to_string()));
    config.voice.api_url = model.serve().await;
    config
}

/// The setup a phone begins a talk with, asking for a model of its own, and
/// resuming a talk that went before.
fn usual_setup() -> Value {
    json!({ "setup": {
        "model": "models/the-dearest",
        "generationConfig": {},
        "contextWindowCompression": { "slidingWindow": {} },
        "sessionResumption": { "handle": "the-handle" },
    } })
}

/// Begins a talk as a phone does: whose session it is, then the setup.
async fn begin(gateway: &str, session: Option<&str>, setup: Value) -> Phone {
    let live = format!("{gateway}/voice/live").replacen("http", "ws", 1);
    let (mut phone, _) = tokio_tungstenite::connect_async(live).await.unwrap();
    for message in [json!({ "session": session }), setup] {
        phone
            .send(Message::text(message.to_string()))
            .await
            .unwrap();
    }
    phone
}

async fn say(phone: &mut Phone, text: &str) {
    let said = json!({ "realtimeInput": { "text": text } });
    phone.send(Message::text(said.to_string())).await.unwrap();
}

/// What the phone hears next, or the code its talk was ended with.
async fn hear(phone: &mut Phone) -> Result<Value, u16> {
    match phone.next().await {
        Some(Ok(Message::Binary(bytes))) => Ok(serde_json::from_slice(&bytes).unwrap()),
        Some(Ok(Message::Close(Some(closed)))) => Err(closed.code.into()),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_talk_is_passed_along_both_ways_with_the_gateways_key_and_model() {
    let model = VoiceModel::default();
    let gateway = serve(router(voice_config(&model).await)).await;

    let mut phone = begin(&gateway, None, usual_setup()).await;

    assert_eq!(hear(&mut phone).await, Ok(json!({ "setupComplete": {} })));
    say(&mut phone, "Hola").await;
    let sound = hear(&mut phone).await.unwrap();
    assert_eq!(
        sound["serverContent"]["modelTurn"]["parts"][0]["inlineData"]["data"],
        "AAAA"
    );
    assert_eq!(
        hear(&mut phone).await.unwrap()["serverContent"]["turnComplete"],
        true
    );

    assert_eq!(*model.key.lock().unwrap(), "the-voice-key");

    // A talk in which the provider would run something itself, and bill
    // for it apart, does not begin.
    let searching = json!({ "setup": { "tools": [{ "googleSearch": {} }] } });
    let mut searching = begin(&gateway, None, searching).await;
    assert_eq!(hear(&mut searching).await, Err(4400));
    // The model is the gateway's to say; who the phone is stays here; the
    // rest of the setup goes as it is.
    assert_eq!(
        *model.heard.lock().unwrap(),
        [
            json!({ "setup": {
                "model": "models/gemini-3.8-live",
                "generationConfig": {},
                "contextWindowCompression": { "slidingWindow": {} },
                "sessionResumption": { "handle": "the-handle" },
            } }),
            json!({ "realtimeInput": { "text": "Hola" } }),
        ]
    );
}

/// What a turn that heard 1000 tokens of sound and said 500 is reported to
/// have used: it costs 0.9 cents, 90 credits.
fn a_turns_usage() -> Value {
    let sound = |tokens: u64| json!([{ "modality": "AUDIO", "tokenCount": tokens }]);
    json!({
        "promptTokenCount": 1000,
        "promptTokensDetails": sound(1000),
        "responseTokenCount": 500,
        "responseTokensDetails": sound(500),
    })
}

const A_TURN: i64 = 90;

/// A gateway whose voice model is `model`, for whoever signs in, with their
/// plans' credits in `ledger`.
async fn paying_voice_config(model: &VoiceModel, ledger: &Ledger) -> Config {
    let mut config = voice_config(model).await;
    config.paying = Some(paying(ledger).await);
    config.other_calls = common::UNHURRIED;
    config
}

/// Until `ledger` says its only customer has `credits`, for a while.
async fn until_left(ledger: &Ledger, credits: i64) {
    for _ in 0..100 {
        if ledger.credits(&ledger.customer()) == Some(credits) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(ledger.credits(&ledger.customer()), Some(credits));
}

#[tokio::test]
async fn a_talk_is_paid_turn_by_turn_and_ends_when_the_credits_do() {
    let model = VoiceModel {
        usage: a_turns_usage(),
        ..VoiceModel::default()
    };
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(100));
    let gateway = serve(router(paying_voice_config(&model, &ledger).await)).await;

    // Nobody signed in, then nobody's plan: no talk begins, and the model
    // hears nothing.
    let mut phone = begin(&gateway, None, usual_setup()).await;
    assert_eq!(hear(&mut phone).await, Err(4401));
    let maria = sign_in(&gateway, &google, "maria").await;
    let mut phone = begin(&gateway, Some(&maria), usual_setup()).await;
    // A phone that goes on talking still hears why: the socket is not cut
    // off, which a webview would tell of with a code of its own.
    for _ in 0..50 {
        say(&mut phone, &"so ".repeat(10_000)).await;
    }
    assert_eq!(hear(&mut phone).await, Err(4402));
    assert!(phone.next().await.is_none());
    assert!(model.heard.lock().unwrap().is_empty());

    buy(&gateway, &maria, "token-1").await;
    let mut phone = begin(&gateway, Some(&maria), usual_setup()).await;
    hear(&mut phone).await.unwrap();
    say(&mut phone, "Hola").await;
    hear(&mut phone).await.unwrap();
    hear(&mut phone).await.unwrap();
    // The next turn costs more than the 10 that are left: it is heard, and
    // then the talk ends.
    say(&mut phone, "I ara?").await;
    hear(&mut phone).await.unwrap();
    hear(&mut phone).await.unwrap();
    assert_eq!(hear(&mut phone).await, Err(4402));
    assert_eq!(ledger.credits(&ledger.customer()), Some(0));
}

#[tokio::test]
async fn a_talk_goes_on_while_a_coding_call_holds_back_the_rest_of_the_credits() {
    let model = VoiceModel {
        usage: a_turns_usage(),
        ..VoiceModel::default()
    };
    let coding = Provider::answering(vec![said(json!([]), 1000, 100)])
        .slowly(Duration::from_secs(1));
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(1_000));
    let mut config = paying_voice_config(&model, &ledger).await;
    config.coding.api_key = Some("the-secret-key".to_string());
    config.coding.api_url = coding.serve("/v1/messages").await;
    let gateway = serve(router(config)).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;

    let mut phone = begin(&gateway, Some(&maria), usual_setup()).await;
    hear(&mut phone).await.unwrap();
    // A change's call, let in for all the credits no call reserved.
    let changing = {
        let (gateway, maria) = (gateway.clone(), maria.clone());
        let asked = json!({ "messages": [{ "role": "user", "content": "Hola" }] });
        tokio::spawn(async move {
            post_as(&format!("{gateway}/coding/messages"), Some(&maria), &asked).await
        })
    };
    tokio::time::sleep(Duration::from_millis(300)).await;

    for _ in 0..2 {
        say(&mut phone, "Hola").await;
        hear(&mut phone).await.unwrap();
        hear(&mut phone).await.unwrap();
    }
    until_left(&ledger, 1_000 - 2 * A_TURN).await;

    assert_eq!(changing.await.unwrap().0, StatusCode::OK);
    say(&mut phone, "Hola").await;
    hear(&mut phone).await.unwrap();
    hear(&mut phone).await.unwrap();
    until_left(&ledger, 1_000 - 3 * A_TURN - 30).await;
}

#[tokio::test]
async fn the_turn_the_model_was_saying_when_the_phone_left_is_paid() {
    let model = VoiceModel {
        usage: a_turns_usage(),
        thinks_for: Duration::from_millis(300),
        ..VoiceModel::default()
    };
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(1_000));
    let gateway = serve(router(paying_voice_config(&model, &ledger).await)).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;

    let mut phone = begin(&gateway, Some(&maria), usual_setup()).await;
    hear(&mut phone).await.unwrap();
    say(&mut phone, "Hola").await;
    phone.close(None).await.unwrap();

    until_left(&ledger, 1_000 - A_TURN).await;
}

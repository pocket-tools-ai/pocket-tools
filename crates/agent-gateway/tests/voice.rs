mod common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, UNIX_EPOCH},
};

use agent_gateway::{Config, router};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
};
use common::{Ledger, Signer, buy, payment_config, post_as, serve, sign_in};
use serde_json::{Value, json};

const TALK_ID: &str = "conv_the-talk";

#[derive(Clone, Default)]
struct ElevenLabs {
    down: bool,
    keys: Arc<Mutex<Vec<String>>>,
    agents_asked_for: Arc<Mutex<Vec<String>>>,
    /// `None` until the phone has used the signed URL.
    talk: Arc<Mutex<Option<Value>>>,
}

impl ElevenLabs {
    fn down() -> Self {
        ElevenLabs {
            down: true,
            ..ElevenLabs::default()
        }
    }

    async fn serve(&self) -> String {
        async fn sign(
            State(labs): State<ElevenLabs>,
            headers: HeaderMap,
            Query(asked): Query<HashMap<String, String>>,
        ) -> Response {
            if labs.down {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            labs.heard_key(&headers);
            assert_eq!(asked["include_conversation_id"], "true");
            let agent = &asked["agent_id"];
            labs.agents_asked_for.lock().unwrap().push(agent.clone());
            let signed_url = format!(
                "wss://api.elevenlabs.io/v1/convai/conversation?agent_id={agent}&conversation_signature=the-signature&conversation_id={TALK_ID}"
            );
            Json(json!({ "signed_url": signed_url })).into_response()
        }
        async fn talk(
            State(labs): State<ElevenLabs>,
            headers: HeaderMap,
            Path(id): Path<String>,
        ) -> Response {
            labs.heard_key(&headers);
            assert_eq!(id, TALK_ID);
            match labs.talk.lock().unwrap().clone() {
                Some(talk) => Json(talk).into_response(),
                None => StatusCode::NOT_FOUND.into_response(),
            }
        }
        let app = Router::new()
            .route("/v1/convai/conversation/get-signed-url", get(sign))
            .route("/v1/convai/conversations/{id}", get(talk))
            .with_state(self.clone());
        serve(app).await
    }

    fn heard_key(&self, headers: &HeaderMap) {
        let key = headers["xi-api-key"].to_str().unwrap().to_string();
        self.keys.lock().unwrap().push(key);
    }

    fn keys(&self) -> Vec<String> {
        self.keys.lock().unwrap().clone()
    }

    fn talk_is(&self, status: &str, dollars: Option<f64>) {
        let talk = json!({
            "conversation_id": TALK_ID,
            "status": status,
            "metadata": { "call_duration_secs": 95, "cost_fiat": dollars },
        });
        *self.talk.lock().unwrap() = Some(talk);
    }
}

async fn voice_config(labs: &ElevenLabs) -> Config {
    let mut config = Config::new(None, Some("the-voice-key".to_string()));
    config.voice.api.api_url = labs.serve().await;
    config.voice.agent_id = Some("the-agent".to_string());
    config
}

async fn paying_voice_config(labs: &ElevenLabs, ledger: &Ledger) -> Config {
    let mut config = voice_config(labs).await;
    config.voice.charged_every = Duration::from_millis(50);
    config.payment = Some(payment_config(ledger).await);
    config.other_calls = common::UNHURRIED;
    config
}

async fn talk(gateway: &str, session: Option<&str>) -> (StatusCode, Value) {
    post_as(&format!("{gateway}/voice/talk"), session, &json!({})).await
}

fn left(ledger: &Ledger) -> i64 {
    ledger.credits(&ledger.customer()).unwrap()
}

async fn left_once_it_changes_from(ledger: &Ledger, credits: i64) -> i64 {
    for _ in 0..40 {
        if left(ledger) != credits {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    left(ledger)
}

#[tokio::test]
async fn a_free_gateway_answers_a_talk_with_a_signed_url_as_a_tanstack_token() {
    let labs = ElevenLabs::default();
    let gateway = serve(router(voice_config(&labs).await)).await;

    let (status, token) = talk(&gateway, None).await;

    assert_eq!(status, StatusCode::OK, "{token}");
    assert_eq!(token["provider"], "elevenlabs");
    let signed_url = token["token"].as_str().unwrap();
    assert!(
        signed_url
            .starts_with("wss://api.elevenlabs.io/v1/convai/conversation?agent_id=the-agent&")
    );
    assert!(signed_url.ends_with(&format!("conversation_id={TALK_ID}")));
    assert_eq!(
        token["config"],
        json!({ "providerOptions": { "agentId": "the-agent" } })
    );
    let now = UNIX_EPOCH.elapsed().unwrap().as_millis() as u64;
    let expires_at = token["expiresAt"].as_u64().unwrap();
    assert!((now + 14 * 60_000..=now + 15 * 60_000).contains(&expires_at));
    assert_eq!(labs.keys(), ["the-voice-key"]);
    assert_eq!(*labs.agents_asked_for.lock().unwrap(), ["the-agent"]);
}

#[tokio::test]
async fn a_gateway_without_the_key_or_the_agent_says_voice_is_not_set_up() {
    let labs = ElevenLabs::default();
    let mut without_key = voice_config(&labs).await;
    without_key.voice.api.api_key = None;
    let mut without_agent = voice_config(&labs).await;
    without_agent.voice.agent_id = None;

    for config in [without_key, without_agent] {
        let (status, answer) = talk(&serve(router(config)).await, None).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(answer["kind"], "voice_not_set_up");
    }
    assert!(labs.keys().is_empty());
}

#[tokio::test]
async fn on_a_paying_gateway_only_someone_signed_in_with_credits_left_may_talk() {
    let labs = ElevenLabs::default();
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(1_000));
    let gateway = serve(router(paying_voice_config(&labs, &ledger).await)).await;

    assert_eq!(talk(&gateway, None).await.0, StatusCode::UNAUTHORIZED);
    let maria = sign_in(&gateway, &google, "maria").await;
    assert_eq!(
        talk(&gateway, Some(&maria)).await.0,
        StatusCode::PAYMENT_REQUIRED
    );
    assert!(labs.keys().is_empty());

    buy(&gateway, &maria, "token-1").await;
    assert_eq!(talk(&gateway, Some(&maria)).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_paid_talk_is_charged_what_elevenlabs_says_it_cost_once_it_is_over() {
    let labs = ElevenLabs::default();
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(1_000));
    let gateway = serve(router(paying_voice_config(&labs, &ledger).await)).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;

    assert_eq!(talk(&gateway, Some(&maria)).await.0, StatusCode::OK);
    // Not begun yet: ElevenLabs knows no such talk.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(left(&ledger), 1_000);
    labs.talk_is("done", Some(0.0634));

    assert_eq!(left_once_it_changes_from(&ledger, 1_000).await, 1_000 - 634);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(left(&ledger), 1_000 - 634, "charged once");
    assert!(labs.keys().iter().all(|key| key == "the-voice-key"));
}

#[tokio::test]
async fn a_talk_still_going_on_is_not_charged_yet() {
    let labs = ElevenLabs::default();
    let (google, ledger) = (Signer::google(), Ledger::whose_plans_give(1_000));
    let gateway = serve(router(paying_voice_config(&labs, &ledger).await)).await;
    let maria = sign_in(&gateway, &google, "maria").await;
    buy(&gateway, &maria, "token-1").await;

    talk(&gateway, Some(&maria)).await;
    labs.talk_is("in-progress", Some(0.01));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(left(&ledger), 1_000);

    labs.talk_is("processing", None);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(left(&ledger), 1_000);
}

#[tokio::test]
async fn elevenlabs_down_answers_bad_gateway() {
    let gateway = serve(router(voice_config(&ElevenLabs::down()).await)).await;

    let (status, answer) = talk(&gateway, None).await;

    assert_eq!(status, StatusCode::BAD_GATEWAY);
    assert_eq!(answer["kind"], "voice_model_unreachable");
}

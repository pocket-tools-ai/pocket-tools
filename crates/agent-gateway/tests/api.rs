use std::{
    collections::VecDeque,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use agent_gateway::{Config, RateLimit, router};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde_json::{Value, json};
use tool_editor::{Block, GatewayModel, Message, Model, ModelError, Request};

/// What the model's provider was sent on one call.
#[derive(Clone)]
struct Call {
    headers: HeaderMap,
    body: Value,
}

/// Stands for a provider's API: answers what the test wrote for it, and
/// keeps what it was sent.
#[derive(Clone, Default)]
struct Provider {
    answers: Arc<Mutex<VecDeque<(StatusCode, Value)>>>,
    calls: Arc<Mutex<Vec<Call>>>,
}

impl Provider {
    fn answering(answers: Vec<(StatusCode, Value)>) -> Self {
        Provider {
            answers: Arc::new(Mutex::new(answers.into())),
            calls: Arc::default(),
        }
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    /// Serves at `path`; gives the URL to reach it at.
    async fn serve(&self, path: &str) -> String {
        async fn answer(
            State(provider): State<Provider>,
            headers: HeaderMap,
            Json(body): Json<Value>,
        ) -> (StatusCode, Json<Value>) {
            provider.calls.lock().unwrap().push(Call { headers, body });
            let (status, answer) = provider
                .answers
                .lock()
                .unwrap()
                .pop_front()
                .expect("an answer for every call");
            (status, Json(answer))
        }
        let app = Router::new()
            .route(path, post(answer))
            .with_state(self.clone());
        serve(app).await
    }
}

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    url
}

/// A gateway whose coding model is `provider`; gives the gateway's URL.
async fn gateway_coding_with(provider: &Provider) -> String {
    let mut config = Config::new(Some("the-secret-key".to_string()), None);
    config.coding.api_url = provider.serve("/v1/messages").await;
    serve(router(config)).await
}

fn said(content: Value) -> (StatusCode, Value) {
    (
        StatusCode::OK,
        json!({ "role": "assistant", "content": content, "stop_reason": "end_turn" }),
    )
}

async fn post_json(url: &str, body: &Value) -> (StatusCode, Value) {
    let response = reqwest::Client::new()
        .post(url)
        .json(body)
        .send()
        .await
        .unwrap();
    let status = StatusCode::from_u16(response.status().as_u16()).unwrap();
    (status, response.json().await.unwrap())
}

#[tokio::test]
async fn a_coding_call_is_made_with_the_gateways_key_and_model() {
    let provider = Provider::answering(vec![said(json!([{ "type": "text", "text": "Hola" }]))]);
    let gateway = gateway_coding_with(&provider).await;

    let (status, answer) = post_json(
        &format!("{gateway}/coding/messages"),
        &json!({
            "model": "the-dearest-model",
            "max_tokens": 1_000_000,
            "stream": true,
            "system": "You change a tool.",
            "messages": [{ "role": "user", "content": "Hola" }],
        }),
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["content"][0]["text"], "Hola");
    let call = &provider.calls()[0];
    assert_eq!(call.headers["x-api-key"], "the-secret-key");
    assert_eq!(call.headers["anthropic-version"], "2023-06-01");
    // The phone picks neither the model nor how much it may write, and
    // nothing the gateway does not know goes through.
    assert_eq!(
        call.body,
        json!({
            "model": "claude-sonnet-5-5",
            "max_tokens": 32_000,
            "cache_control": { "type": "ephemeral" },
            "system": "You change a tool.",
            "messages": [{ "role": "user", "content": "Hola" }],
        })
    );
}

#[tokio::test]
async fn only_tools_the_phone_runs_itself_reach_the_coding_model() {
    let provider = Provider::answering(vec![said(json!([]))]);
    let gateway = gateway_coding_with(&provider).await;
    let own = json!({ "name": "list_files", "description": "Lists files", "input_schema": { "type": "object" } });
    let call = |tools: Value| {
        let body = json!({ "messages": [{ "role": "user", "content": "Hola" }], "tools": tools });
        let url = format!("{gateway}/coding/messages");
        async move { post_json(&url, &body).await.0 }
    };

    // One the provider would run, and bill for, is not passed on.
    let searching = json!({ "type": "web_search_20250305", "name": "web_search" });
    assert_eq!(call(json!([own, searching])).await, StatusCode::BAD_REQUEST);
    assert!(provider.calls().is_empty());

    assert_eq!(call(json!([own])).await, StatusCode::OK);
    assert_eq!(provider.calls()[0].body["tools"], json!([own]));
}

#[tokio::test]
async fn the_agents_model_talks_to_the_coding_model_through_the_gateway() {
    let thinking = json!({ "type": "thinking", "thinking": "…", "signature": "abc" });
    let provider = Provider::answering(vec![
        said(json!([
            thinking,
            { "type": "tool_use", "id": "call-1", "name": "list_files", "input": {} },
        ])),
        (
            StatusCode::OK,
            json!({ "content": [{ "type": "text", "text": "Massa ll" }], "stop_reason": "max_tokens" }),
        ),
        (
            StatusCode::TOO_MANY_REQUESTS,
            json!({ "type": "error", "error": { "type": "rate_limit_error", "message": "slow down" } }),
        ),
    ]);
    let model = GatewayModel::new(&gateway_coding_with(&provider).await);
    let mut messages = vec![Message::user("Quins fitxers hi ha?")];
    let ask = async |messages: &[Message]| {
        let request = Request {
            system: "You change a tool.",
            tools: &[],
            messages,
        };
        model.respond(request).await
    };

    let first = ask(&messages).await.unwrap();

    assert_eq!(
        first,
        [
            Block::Opaque(thinking.clone()),
            Block::ToolUse {
                id: "call-1".to_string(),
                name: "list_files".to_string(),
                input: json!({}),
            },
        ]
    );

    // What the model thought goes back as it came, with what the tool said.
    messages.push(Message {
        role: tool_editor::Role::Assistant,
        content: first,
    });
    messages.push(Message {
        role: tool_editor::Role::User,
        content: vec![Block::ToolResult {
            tool_use_id: "call-1".to_string(),
            content: "- index.html (13 bytes)".to_string(),
            is_error: false,
        }],
    });
    assert_eq!(ask(&messages).await, Err(ModelError::CutShort));
    let sent = &provider.calls()[1].body["messages"];
    assert_eq!(sent[1]["content"][0], thinking);
    assert_eq!(
        sent[2]["content"][0],
        json!({
            "type": "tool_result",
            "tool_use_id": "call-1",
            "content": "- index.html (13 bytes)",
            "is_error": false,
        })
    );

    // A refusal comes through in the provider's own words.
    assert_eq!(
        ask(&messages).await,
        Err(ModelError::Refused {
            status: 429,
            message: "slow down".to_string(),
        })
    );
}

#[tokio::test]
async fn a_voice_session_is_a_token_for_the_gateways_voice_model() {
    let provider = Provider::answering(vec![(
        StatusCode::OK,
        json!({ "name": "auth_tokens/one-session" }),
    )]);
    let mut config = Config::new(None, Some("the-voice-key".to_string()));
    config.voice.api_url = provider.serve("/v1beta/auth_tokens").await;
    let socket = config.voice.api_url.replacen("http", "ws", 1);
    let gateway = serve(router(config)).await;

    let (status, session) = post_json(&format!("{gateway}/voice/session"), &json!({})).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        session,
        json!({
            "provider": "gemini-live",
            "url": format!("{socket}/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContentConstrained"),
            "token": "auth_tokens/one-session",
            "model": "gemini-3.8-live",
        })
    );
    let call = &provider.calls()[0];
    assert_eq!(call.headers["x-goog-api-key"], "the-voice-key");
    assert_eq!(call.body["uses"], 1);
    assert_eq!(
        call.body["liveConnectConstraints"],
        json!({ "model": "models/gemini-3.8-live" })
    );
    // It must be started within the minute.
    let start_by = call.body["newSessionExpireTime"].as_str().unwrap();
    let start_by = chrono::DateTime::parse_from_rfc3339(start_by).unwrap();
    let left = start_by.signed_duration_since(chrono::Utc::now());
    assert!((50..=60).contains(&left.num_seconds()), "{left}");
}

#[tokio::test]
async fn a_gateway_without_keys_says_what_is_not_set_up() {
    let gateway = serve(router(Config::new(None, None))).await;

    let (status, answer) = post_json(&format!("{gateway}/voice/session"), &json!({})).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(answer["error"], "voice is not set up on this gateway");

    let (status, answer) = post_json(&format!("{gateway}/coding/messages"), &json!({})).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        answer["error"],
        "the coding model is not set up on this gateway"
    );
}

#[tokio::test]
async fn one_client_can_only_call_so_often() {
    let provider = Provider::answering(vec![said(json!([])), said(json!([]))]);
    let mut config = Config::new(Some("the-secret-key".to_string()), None);
    config.coding.api_url = provider.serve("/v1/messages").await;
    config.coding_calls = RateLimit {
        burst: 2,
        every: Duration::from_secs(60),
    };
    let gateway = serve(router(config)).await;
    let call = || async {
        let response = reqwest::Client::new()
            .post(format!("{gateway}/coding/messages"))
            .json(&json!({ "messages": [] }))
            .send()
            .await
            .unwrap();
        response.status().as_u16()
    };

    assert_eq!([call().await, call().await, call().await], [200, 200, 429]);
    assert_eq!(provider.calls().len(), 2);
}

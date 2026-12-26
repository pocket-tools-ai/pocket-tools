//! What the gateway's tests stand on: simulations of a model's provider, for
//! those who sign people in and for RevenueCat.
#![allow(dead_code)]

use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use agent_gateway::{Config, PaymentConfig, RateLimit, RevenueCat, SignIn, SignInProvider};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use jsonwebtoken::{
    Algorithm, EncodingKey, Header,
    jwk::{Jwk, JwkSet},
};
use rsa::{RsaPrivateKey, pkcs1::EncodeRsaPrivateKey};
use serde_json::{Value, json};

pub async fn serve(app: Router) -> String {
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

/// A call with this body, as whoever this session is for: how it went, and
/// what was answered.
pub async fn post_as(url: &str, session: Option<&str>, body: &Value) -> (StatusCode, Value) {
    let mut call = reqwest::Client::new().post(url).json(body);
    if let Some(session) = session {
        call = call.bearer_auth(session);
    }
    let response = call.send().await.unwrap();
    let status = StatusCode::from_u16(response.status().as_u16()).unwrap();
    (status, response.json().await.unwrap_or_default())
}

pub async fn get_as(url: &str, session: Option<&str>) -> (StatusCode, Value) {
    let mut call = reqwest::Client::new().get(url);
    if let Some(session) = session {
        call = call.bearer_auth(session);
    }
    let response = call.send().await.unwrap();
    let status = StatusCode::from_u16(response.status().as_u16()).unwrap();
    (status, response.json().await.unwrap_or_default())
}

pub async fn post_json(url: &str, body: &Value) -> (StatusCode, Value) {
    post_as(url, None, body).await
}

/// What a simulated service was sent on one call.
#[derive(Clone)]
pub struct Call {
    pub headers: HeaderMap,
    pub body: Value,
}

/// Stands for a provider's Messages API: answers what the test wrote for
/// it, a message streamed event by event as the API streams it, and keeps
/// what it was sent.
#[derive(Clone, Default)]
pub struct Provider {
    answers: Arc<Mutex<VecDeque<(StatusCode, Value)>>>,
    calls: Arc<Mutex<Vec<Call>>>,
    thinks_for: Duration,
    writes_every: Duration,
    hung_up_on: Arc<AtomicBool>,
}

/// Marks an answer dropped before its last event went out.
struct HangUp {
    hung_up_on: Arc<AtomicBool>,
    finished: bool,
}

impl Drop for HangUp {
    fn drop(&mut self) {
        if !self.finished {
            self.hung_up_on.store(true, Ordering::SeqCst);
        }
    }
}

fn event(data: Value) -> String {
    let kind = data["type"].as_str().unwrap().to_string();
    format!("event: {kind}\ndata: {data}\n\n")
}

/// A whole message of the Messages API as the events that stream it.
pub fn streamed(message: &Value) -> Vec<String> {
    let mut start = message.clone();
    start["content"] = json!([]);
    let usage = message.get("usage").cloned();
    if let Some(usage) = &usage {
        start["usage"] = json!({ "input_tokens": usage["input_tokens"], "output_tokens": 1 });
    }
    let mut events = vec![event(json!({ "type": "message_start", "message": start }))];
    let content = message["content"].as_array().cloned().unwrap_or_default();
    for (index, block) in content.into_iter().enumerate() {
        let (began, delta) = match block["type"].as_str() {
            Some("text") => (
                json!({ "type": "text", "text": "" }),
                json!({ "type": "text_delta", "text": block["text"] }),
            ),
            Some("tool_use") => (
                json!({ "type": "tool_use", "id": block["id"], "name": block["name"], "input": {} }),
                json!({ "type": "input_json_delta", "partial_json": block["input"].to_string() }),
            ),
            _ => (block, json!({ "type": "text_delta", "text": "" })),
        };
        events.push(event(
            json!({ "type": "content_block_start", "index": index, "content_block": began }),
        ));
        events.push(event(
            json!({ "type": "content_block_delta", "index": index, "delta": delta }),
        ));
        events.push(event(
            json!({ "type": "content_block_stop", "index": index }),
        ));
    }
    let mut ended =
        json!({ "type": "message_delta", "delta": { "stop_reason": message["stop_reason"] } });
    if let Some(usage) = usage {
        ended["usage"] = json!({ "output_tokens": usage["output_tokens"] });
        if let Some(server_tool_use) = usage.get("server_tool_use") {
            ended["usage"]["server_tool_use"] = server_tool_use.clone();
        }
    }
    events.push(event(ended));
    events.push(event(json!({ "type": "message_stop" })));
    events
}

impl Provider {
    pub fn answering(answers: Vec<(StatusCode, Value)>) -> Self {
        Provider {
            answers: Arc::new(Mutex::new(answers.into())),
            ..Provider::default()
        }
    }

    /// Answers each call only after `a_while`.
    pub fn slowly(self, a_while: Duration) -> Self {
        Provider {
            thinks_for: a_while,
            ..self
        }
    }

    /// Streams each event of an answer `apart` from the one before.
    pub fn writing_every(self, apart: Duration) -> Self {
        Provider {
            writes_every: apart,
            ..self
        }
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    /// Whoever called left before the last event of an answer.
    pub fn was_hung_up_on(&self) -> bool {
        self.hung_up_on.load(Ordering::SeqCst)
    }

    /// Serves at `path`; gives the URL to reach it at.
    pub async fn serve(&self, path: &str) -> String {
        async fn answer(
            State(provider): State<Provider>,
            headers: HeaderMap,
            Json(body): Json<Value>,
        ) -> Response {
            provider.calls.lock().unwrap().push(Call { headers, body });
            tokio::time::sleep(provider.thinks_for).await;
            let (status, answer) = provider
                .answers
                .lock()
                .unwrap()
                .pop_front()
                .expect("an answer for every call");
            if status != StatusCode::OK {
                return (status, Json(answer)).into_response();
            }
            let hang_up = HangUp {
                hung_up_on: provider.hung_up_on.clone(),
                finished: false,
            };
            let apart = provider.writes_every;
            let events = futures_util::stream::unfold(
                (streamed(&answer).into_iter(), hang_up),
                move |(mut events, mut hang_up)| async move {
                    tokio::time::sleep(apart).await;
                    let next = events.next();
                    hang_up.finished = next.is_none();
                    Some((Ok::<_, std::io::Error>(next?), (events, hang_up)))
                },
            );
            let streaming = [(header::CONTENT_TYPE, "text/event-stream")];
            (streaming, Body::from_stream(events)).into_response()
        }
        let app = Router::new()
            .route(path, post(answer))
            .with_state(self.clone());
        serve(app).await
    }
}

/// What the coding model answers, having read and written this much.
pub fn said(content: Value, read: u64, written: u64) -> (StatusCode, Value) {
    (
        StatusCode::OK,
        json!({
            "type": "message",
            "role": "assistant",
            "content": content,
            "stop_reason": "end_turn",
            "usage": { "input_tokens": read, "output_tokens": written },
        }),
    )
}

/// The data of every event of a streamed answer.
pub fn events_of(stream: &str) -> Vec<Value> {
    let data = stream
        .lines()
        .filter_map(|line| line.strip_prefix("data: "));
    data.map(|data| serde_json::from_str(data).unwrap())
        .collect()
}

/// A coding call with this body, as whoever this session is for: how it
/// went, and what was answered, a refusal's JSON or a stream's text.
pub async fn coding_call(
    gateway: &str,
    session: Option<&str>,
    body: &Value,
) -> (StatusCode, String) {
    let mut call = reqwest::Client::new()
        .post(format!("{gateway}/v1/messages?beta=true"))
        .json(body);
    if let Some(session) = session {
        call = call.bearer_auth(session);
    }
    let response = call.send().await.unwrap();
    let status = StatusCode::from_u16(response.status().as_u16()).unwrap();
    (status, response.text().await.unwrap())
}

/// The app's client ids at Google, for phones and for computers, and its
/// bundle id at Apple.
pub const CLIENT_ID: &str = "the-app.apps.googleusercontent.com";
pub const DESKTOP_CLIENT_ID: &str = "the-app-on-computers.apps.googleusercontent.com";
pub const BUNDLE_ID: &str = "cat.einesdebutxaca.app";

/// Stands for someone who signs people in, Google or Apple: a key,
/// published where they publish their own, and tokens signed with it.
pub struct Signer {
    pub name: &'static str,
    issuer: &'static str,
    app: &'static str,
    key: EncodingKey,
}

impl Signer {
    /// Making a key takes a moment: every test's signers have the same one.
    fn key() -> EncodingKey {
        static KEY: OnceLock<EncodingKey> = OnceLock::new();
        KEY.get_or_init(Signer::new_key).clone()
    }

    fn new_key() -> EncodingKey {
        let key = RsaPrivateKey::new(&mut rand::rng(), 2048).unwrap();
        EncodingKey::from_rsa_der(key.to_pkcs1_der().unwrap().as_bytes())
    }

    pub fn google() -> Self {
        Signer {
            name: "google",
            issuer: "https://accounts.google.com",
            app: CLIENT_ID,
            key: Signer::key(),
        }
    }

    pub fn apple() -> Self {
        Signer {
            name: "apple",
            issuer: "https://appleid.apple.com",
            app: BUNDLE_ID,
            key: Signer::key(),
        }
    }

    /// Someone who signs as Google does, with a key of their own.
    pub fn impostor() -> Self {
        Signer {
            key: Signer::new_key(),
            ..Signer::google()
        }
    }

    /// Serves the keys; gives the URL they are at.
    pub async fn serve(&self) -> String {
        let mut key = Jwk::from_encoding_key(&self.key, Algorithm::RS256).unwrap();
        key.common.key_id = Some("key-1".to_string());
        let keys = JwkSet { keys: vec![key] };
        let app = Router::new().route("/keys", get(async move || Json(keys)));
        format!("{}/keys", serve(app).await)
    }

    /// The token the phone's sheet hands the app for `who`, with these
    /// claims over the usual ones.
    pub fn token_with(&self, who: &str, claims: Value) -> String {
        let mut token = json!({
            "iss": self.issuer,
            "aud": self.app,
            "sub": who,
            "email": format!("{who}@example.com"),
            "exp": std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() + 3600,
        });
        let claims = claims.as_object().unwrap().clone();
        token.as_object_mut().unwrap().extend(claims);
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some("key-1".to_string());
        jsonwebtoken::encode(&header, &token, &self.key).unwrap()
    }

    pub fn token(&self, who: &str) -> String {
        self.token_with(who, json!({}))
    }
}

/// Stands for RevenueCat: keeps each customer's credits, and gives a plan's
/// to the customer whose purchase it is handed.
#[derive(Clone, Default)]
pub struct Ledger {
    credits: Arc<Mutex<HashMap<String, i64>>>,
    /// What a purchase gives the customer it is handed over for.
    plan_gives: i64,
    /// The purchases handed over: the headers and the body of each.
    pub purchases: Arc<Mutex<Vec<Call>>>,
    /// Each customer's, one for each purchase, renewing at `RENEWS_AT`.
    subscriptions: Arc<Mutex<HashMap<String, Vec<Value>>>>,
    down: Arc<std::sync::atomic::AtomicBool>,
    takes_nothing: Arc<std::sync::atomic::AtomicBool>,
    /// How often credits were asked to be taken, taken or not.
    pub takings_asked: Arc<std::sync::atomic::AtomicUsize>,
}

pub const CURRENCY: &str = "CRD";
/// When every plan bought renews, in milliseconds since the epoch.
pub const RENEWS_AT: u64 = 1_900_000_000_000;

impl Ledger {
    pub fn whose_plans_give(credits: i64) -> Self {
        Ledger {
            plan_gives: credits,
            ..Ledger::default()
        }
    }

    /// From now on RevenueCat answers nothing, until it is `up` again.
    pub fn go_down(&self) {
        self.down.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn come_back_up(&self) {
        self.down.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// From now on RevenueCat says what customers have, but takes nothing,
    /// until it `takes_again`.
    pub fn take_nothing(&self) {
        self.takes_nothing
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn take_again(&self) {
        self.takes_nothing
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }

    fn is_down(&self) -> Result<(), (StatusCode, Json<Value>)> {
        if self.down.load(std::sync::atomic::Ordering::SeqCst) {
            return Err((StatusCode::SERVICE_UNAVAILABLE, Json(json!({}))));
        }
        Ok(())
    }

    /// What a customer has, if RevenueCat ever heard of them.
    pub fn credits(&self, customer: &str) -> Option<i64> {
        self.credits.lock().unwrap().get(customer).copied()
    }

    /// The only customer there is.
    pub fn customer(&self) -> String {
        let credits = self.credits.lock().unwrap();
        assert_eq!(credits.len(), 1, "{credits:?}");
        credits.keys().next().unwrap().clone()
    }

    fn balances(credits: i64) -> Json<Value> {
        Json(json!({
            "object": "list",
            "items": [{ "object": "virtual_currency_balance", "currency_code": CURRENCY, "balance": credits }],
        }))
    }

    /// Serves RevenueCat's API as a gateway set up with `payment_config` calls it.
    pub async fn serve(&self) -> String {
        type Refused = (StatusCode, Json<Value>);
        fn secret(headers: &HeaderMap) -> Result<(), Refused> {
            if headers["authorization"] == "Bearer the-revenuecat-secret" {
                return Ok(());
            }
            Err((StatusCode::UNAUTHORIZED, Json(json!({}))))
        }
        async fn balance(
            State(ledger): State<Ledger>,
            Path((project, customer)): Path<(String, String)>,
            headers: HeaderMap,
        ) -> Result<Json<Value>, Refused> {
            ledger.is_down()?;
            secret(&headers)?;
            assert_eq!(project, "the-project");
            let credits = ledger.credits(&customer);
            let credits = credits.ok_or((StatusCode::NOT_FOUND, Json(json!({}))))?;
            Ok(Ledger::balances(credits))
        }
        async fn take(
            State(ledger): State<Ledger>,
            Path((_, customer)): Path<(String, String)>,
            headers: HeaderMap,
            Json(body): Json<Value>,
        ) -> Result<Json<Value>, Refused> {
            ledger
                .takings_asked
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            ledger.is_down()?;
            if ledger
                .takes_nothing
                .load(std::sync::atomic::Ordering::SeqCst)
            {
                return Err((StatusCode::INTERNAL_SERVER_ERROR, Json(json!({}))));
            }
            secret(&headers)?;
            let by = body["adjustments"][CURRENCY].as_i64().unwrap();
            let mut credits = ledger.credits.lock().unwrap();
            let has = credits.entry(customer).or_default();
            if *has + by < 0 {
                return Err((StatusCode::UNPROCESSABLE_ENTITY, Json(json!({}))));
            }
            *has += by;
            Ok(Ledger::balances(*has))
        }
        async fn purchase(
            State(ledger): State<Ledger>,
            headers: HeaderMap,
            Json(body): Json<Value>,
        ) -> Json<Value> {
            let customer = body["app_user_id"].as_str().unwrap().to_string();
            let mut purchases = ledger.purchases.lock().unwrap();
            // A plan gives its credits once, however often it is handed over.
            if !purchases.iter().any(|known| known.body == body) {
                *ledger
                    .credits
                    .lock()
                    .unwrap()
                    .entry(customer.clone())
                    .or_default() += ledger.plan_gives;
                let subscription = json!({
                    "object": "subscription",
                    "gives_access": true,
                    "auto_renewal_status": "will_renew",
                    "current_period_ends_at": RENEWS_AT,
                });
                let mut subscriptions = ledger.subscriptions.lock().unwrap();
                subscriptions
                    .entry(customer)
                    .or_default()
                    .push(subscription);
            }
            purchases.push(Call { headers, body });
            Json(json!({}))
        }
        async fn subscriptions(
            State(ledger): State<Ledger>,
            Path((_, customer)): Path<(String, String)>,
            headers: HeaderMap,
        ) -> Result<Json<Value>, Refused> {
            ledger.is_down()?;
            secret(&headers)?;
            ledger
                .credits(&customer)
                .ok_or((StatusCode::NOT_FOUND, Json(json!({}))))?;
            let subscriptions = ledger.subscriptions.lock().unwrap();
            let items = subscriptions.get(&customer).cloned().unwrap_or_default();
            Ok(Json(json!({ "object": "list", "items": items })))
        }
        let currencies = "/v2/projects/{project}/customers/{customer}/virtual_currencies";
        let app = Router::new()
            .route(
                "/v2/projects/{project}/customers/{customer}/subscriptions",
                get(subscriptions),
            )
            .route(currencies, get(balance))
            .route(&format!("{currencies}/transactions"), post(take))
            .route("/v1/receipts", post(purchase))
            .with_state(self.clone());
        serve(app).await
    }
}

/// A limit no test runs into.
pub const UNHURRIED: RateLimit = RateLimit {
    burst: 1000,
    every: std::time::Duration::from_millis(1),
};

/// A gateway's settings for who pays: whoever Google or Apple signs in,
/// with their plans' credits in `ledger`.
pub async fn payment_config(ledger: &Ledger) -> PaymentConfig {
    let secret = "a-secret-that-is-long-enough-to-sign-with";
    let mut signin = SignIn::new(secret.to_string());
    let mut google = SignInProvider::google(vec![CLIENT_ID.into(), DESKTOP_CLIENT_ID.into()]);
    google.keys_url = Signer::google().serve().await;
    let mut apple = SignInProvider::apple(BUNDLE_ID.to_string());
    apple.keys_url = Signer::apple().serve().await;
    signin.providers = vec![google, apple];
    let mut revenuecat = RevenueCat::new("the-revenuecat-secret".into(), "the-project".into());
    revenuecat.api_url = ledger.serve().await;
    revenuecat.google_key = Some("the-google-app-key".to_string());
    PaymentConfig { signin, revenuecat }
}

/// Signs `who` in at a gateway, as the app does with the token of the
/// phone's sheet. Gives their session.
pub async fn sign_in(gateway: &str, signer: &Signer, who: &str) -> String {
    let signing_in = json!({ "provider": signer.name, "token": signer.token(who) });
    let (status, answer) = post_json(&format!("{gateway}/session"), &signing_in).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer["session"].as_str().unwrap().to_string()
}

/// Hands a gateway the plan a phone bought under `token` in Google Play.
pub async fn buy(gateway: &str, session: &str, token: &str) -> StatusCode {
    let plan = json!({ "platform": "android", "token": token, "product": "plan_monthly" });
    post_as(&format!("{gateway}/purchases"), Some(session), &plan)
        .await
        .0
}

/// A gateway whose coding model is `provider` and that charges nobody.
pub async fn free_coding_config(provider: &Provider) -> Config {
    let mut config = Config::new(Some("the-secret-key".to_string()), None);
    config.coding.api_url = provider.serve("/v1/messages").await;
    config
}

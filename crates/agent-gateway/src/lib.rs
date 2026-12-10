//! The agent gateway holds the keys of the models the tool editor uses, so that
//! phones hold none. It relays the coding model's calls, and mints the
//! short-lived tokens phones talk to the voice model with, directly.
//! Which models those are is the gateway's to say.

mod coding;
mod voice;

use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};
use tower_http::{
    catch_panic::CatchPanicLayer,
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};

/// How often one client may call a route.
#[derive(Clone, Copy, Debug)]
pub struct RateLimit {
    pub burst: u32,
    pub every: Duration,
}

/// The coding model: the Messages API of whoever serves it.
#[derive(Clone, Debug)]
pub struct Coding {
    pub api_url: String,
    /// Without a key the route answers that coding is not set up.
    pub api_key: Option<String>,
    pub api_version: String,
    pub model: String,
    /// The most one message of the model may weigh, whatever a phone asks.
    pub max_tokens: u64,
    pub patience: Duration,
}

/// The voice model: Gemini's Live API.
#[derive(Clone, Debug)]
pub struct Voice {
    pub api_url: String,
    /// Without a key the route answers that voice is not set up.
    pub api_key: Option<String>,
    pub api_version: String,
    pub model: String,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub coding: Coding,
    pub voice: Voice,
    pub coding_calls: RateLimit,
    pub voice_sessions: RateLimit,
    /// A whole conversation with the files read in it comes in one body.
    pub max_body_bytes: usize,
}

impl Config {
    pub fn new(anthropic_api_key: Option<String>, gemini_api_key: Option<String>) -> Self {
        Config {
            coding: Coding {
                api_url: "https://api.anthropic.com".to_string(),
                api_key: anthropic_api_key,
                api_version: "2023-06-01".to_string(),
                model: "claude-sonnet-5-5".to_string(),
                max_tokens: 32_000,
                patience: Duration::from_secs(300),
            },
            voice: Voice {
                api_url: "https://generativelanguage.googleapis.com".to_string(),
                api_key: gemini_api_key,
                api_version: "v1beta".to_string(),
                model: "gemini-3.8-live".to_string(),
            },
            // One change is a few dozen calls, a second or more apart.
            coding_calls: RateLimit {
                burst: 60,
                every: Duration::from_secs(2),
            },
            voice_sessions: RateLimit {
                burst: 5,
                every: Duration::from_secs(60),
            },
            max_body_bytes: 4 * 1024 * 1024,
        }
    }
}

#[derive(Clone)]
struct AppState {
    config: Arc<Config>,
    http: reqwest::Client,
}

pub(crate) struct ApiError(pub StatusCode, pub String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

pub fn router(config: Config) -> Router {
    let coding = Router::new()
        .route("/coding/messages", post(coding::messages))
        .layer(limited(config.coding_calls));
    let voice = Router::new()
        .route("/voice/session", post(voice::session))
        .layer(limited(config.voice_sessions));
    let state = AppState {
        http: reqwest::Client::new(),
        config: Arc::new(config.clone()),
    };
    Router::new()
        .merge(coding)
        .merge(voice)
        .route("/health", get(async || Json(json!({ "status": "ok" }))))
        .layer(DefaultBodyLimit::max(config.max_body_bytes))
        .layer(CatchPanicLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .with_state(state)
}

fn limited(
    limit: RateLimit,
) -> GovernorLayer<SmartIpKeyExtractor, governor::middleware::NoOpMiddleware, axum::body::Body> {
    // SmartIpKeyExtractor trusts the leftmost X-Forwarded-For address. That is
    // safe only behind exactly one proxy that overwrites the header, as Caddy
    // does by default, with the HTTP port reachable by nobody else.
    let config = GovernorConfigBuilder::default()
        .period(limit.every)
        .burst_size(limit.burst)
        .key_extractor(SmartIpKeyExtractor)
        .finish()
        .expect("burst and period are not zero");
    let config = Arc::new(config);
    let limiter = config.limiter().clone();
    tokio::spawn(async move {
        let mut every_minute = tokio::time::interval(Duration::from_secs(60));
        loop {
            every_minute.tick().await;
            limiter.retain_recent();
        }
    });
    GovernorLayer::new(config)
}

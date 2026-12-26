mod account;
mod coding;
mod credits;
mod error;
mod models;
mod refusal;
mod revenuecat;
mod signin;
mod talk_meter;
mod voice;

use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::{HeaderMap, header},
    routing::{get, post},
};
pub use credits::PaymentConfig;
use refusal::Refusal;
pub use revenuecat::RevenueCat;
use serde_json::json;
pub use signin::{SignInConfig, SignInProvider};
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};
use tower_http::{catch_panic::CatchPanicLayer, trace::TraceLayer};

/// A whole conversation with the files read in it comes in one body.
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug)]
pub struct RateLimit {
    pub burst: u32,
    pub every: Duration,
}

#[derive(Clone, Debug)]
pub struct ModelApi {
    pub api_url: String,
    pub api_key: Option<String>,
}

#[derive(Clone, Debug)]
pub struct VoiceApi {
    pub api: ModelApi,
    /// An id or a name; `None` is ElevenLabs' own choice.
    pub voice_name: Option<String>,
    pub charged_every: Duration,
}

#[derive(Clone)]
pub struct Config {
    pub coding: ModelApi,
    pub voice: VoiceApi,
    /// `None` charges nobody and lets anybody call: for development only.
    pub payment: Option<PaymentConfig>,
    pub coding_calls: RateLimit,
    pub other_calls: RateLimit,
}

impl Config {
    pub fn new(anthropic_api_key: Option<String>, elevenlabs_api_key: Option<String>) -> Self {
        Config {
            coding: ModelApi {
                api_url: "https://api.anthropic.com".to_string(),
                api_key: anthropic_api_key,
            },
            voice: VoiceApi {
                api: ModelApi {
                    api_url: "https://api.elevenlabs.io".to_string(),
                    api_key: elevenlabs_api_key,
                },
                voice_name: None,
                charged_every: Duration::from_secs(30),
            },
            payment: None,
            // One change is a few dozen calls, a second or more apart.
            coding_calls: RateLimit {
                burst: 60,
                every: Duration::from_secs(2),
            },
            // Opening the editor is a talk and a purchase looked at again.
            other_calls: RateLimit {
                burst: 10,
                every: Duration::from_secs(20),
            },
        }
    }
}

#[derive(Clone)]
struct AppState {
    config: Arc<Config>,
    http: reqwest::Client,
    account_credits: Option<Arc<credits::AccountCredits>>,
}

impl AppState {
    /// `None` on a gateway that charges nobody.
    async fn authorize_call_and_reserve_credits<T>(
        &self,
        session: Option<&str>,
        reserving: impl FnOnce(u64) -> Result<(u64, T), Refusal>,
    ) -> Result<Option<(credits::Payer, T)>, Refusal> {
        match &self.account_credits {
            Some(account_credits) => Ok(Some(
                account_credits
                    .authorize_call_and_reserve_credits(session, reserving)
                    .await?,
            )),
            None => Ok(None),
        }
    }
}

pub(crate) fn session(headers: &HeaderMap) -> Option<&str> {
    let authorization = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    authorization.strip_prefix("Bearer ")
}

pub fn router(config: Config) -> Router {
    let http = reqwest::Client::new();
    let account_credits = config
        .payment
        .clone()
        .map(|payment| Arc::new(credits::AccountCredits::new(payment, http.clone())));
    let coding = Router::new()
        .route("/v1/messages", post(coding::messages))
        .layer(limited(config.coding_calls));
    let others = Router::new()
        .route("/voice/live", get(voice::live))
        .merge(account::routes(account_credits.clone()))
        .layer(limited(config.other_calls));
    let state = AppState {
        account_credits,
        http,
        config: Arc::new(config),
    };
    Router::new()
        .merge(coding)
        .merge(others)
        .route("/health", get(async || Json(json!({ "status": "ok" }))))
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(CatchPanicLayer::new())
        .layer(TraceLayer::new_for_http())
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

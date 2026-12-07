mod api_error;
mod endpoints;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    routing::{get, post},
};
use bytes::Bytes;
use endpoints::{check::check, health::health, upload::upload};
use tokio::sync::Semaphore;
use tool::ToolBundle;
use tool_checks::{Finding, FindingKind, Report};
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};
use tower_http::{
    catch_panic::CatchPanicLayer,
    cors::{Any, CorsLayer},
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::api_error::Busy;

/// How often one client may call each group of routes.
#[derive(Clone, Copy, Debug)]
pub struct RateLimit {
    pub burst: u32,
    pub every: Duration,
}

#[derive(Clone, Debug)]
pub struct Config {
    /// The mailbox a tool that passes is handed to, which phones fetch it
    /// from by its hash.
    pub mailbox_url: String,
    /// The tool's hash is appended to this to make its install link.
    pub install_url_prefix: String,
    /// The largest `.tool` file taken, zipped.
    pub max_tool_bytes: usize,
    /// What a `.tool` file may unpack to while it is checked.
    pub max_unpacked_bytes: u64,
    /// Checks run rules: at most this many at once, beyond that `503`.
    pub concurrent_checks: usize,
    pub uploads: RateLimit,
    pub checks: RateLimit,
    pub request_timeout: Duration,
}

impl Config {
    pub fn new(mailbox_url: String) -> Self {
        Config {
            mailbox_url,
            install_url_prefix: "https://einesdebutxaca.cat/install?tool=".to_string(),
            max_tool_bytes: 1024 * 1024,
            max_unpacked_bytes: 16 * 1024 * 1024,
            concurrent_checks: std::thread::available_parallelism().map_or(1, |n| n.get()),
            uploads: RateLimit {
                burst: 5,
                every: Duration::from_secs(60),
            },
            checks: RateLimit {
                burst: 20,
                every: Duration::from_secs(5),
            },
            request_timeout: Duration::from_secs(10),
        }
    }
}

#[derive(Clone)]
struct AppState {
    config: Arc<Config>,
    check_slots: Arc<Semaphore>,
    http: reqwest::Client,
}

impl AppState {
    // The permit goes into the blocking task: if the request gives up, the
    // check still runs to the end and keeps its slot until then.
    async fn check(&self, zip: Bytes, seed: u32) -> Result<Report, Busy> {
        let permit = self
            .check_slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| Busy)?;
        let max_unpacked_bytes = self.config.max_unpacked_bytes;
        let checked = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            match ToolBundle::from_zip(&zip, max_unpacked_bytes) {
                Ok(bundle) => tool_checks::check(&bundle, seed),
                Err(error) => Report::refusing(Finding::new(
                    FindingKind::NotATool,
                    "",
                    format!("this is not a .tool file: {error}"),
                )),
            }
        })
        .await;
        Ok(checked.unwrap_or_else(|error| {
            Report::refusing(Finding::new(
                FindingKind::CheckCrashed,
                "",
                format!("checking the tool failed: {error}"),
            ))
        }))
    }
}

/// The HTTP API agents use: check a tool while building it, and hand one that
/// passes to the mailbox phones fetch tools from. It keeps nothing itself.
pub fn router(config: Config) -> Router {
    let state = AppState {
        check_slots: Arc::new(Semaphore::new(config.concurrent_checks.max(1))),
        config: Arc::new(config.clone()),
        http: reqwest::Client::new(),
    };
    let uploads = Router::new()
        .route("/tools", post(upload))
        .layer(limited(config.uploads));
    let checks = Router::new()
        .route("/check", post(check))
        .layer(limited(config.checks));
    Router::new()
        .merge(uploads)
        .merge(checks)
        .route("/health", get(health))
        .layer(DefaultBodyLimit::max(config.max_tool_bytes))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            config.request_timeout,
        ))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods([axum::http::Method::GET, axum::http::Method::POST])
                .allow_headers(Any),
        )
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
    // safe only because Caddy, with no trusted_proxies, replaces any
    // X-Forwarded-For a client sends, and only Caddy can reach the HTTP port.
    // Put a CDN or another proxy in front of Caddy and clients can fake it.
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

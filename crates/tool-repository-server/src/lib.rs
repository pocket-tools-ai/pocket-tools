mod api_error;
mod endpoints;

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    routing::{get, post},
};
use endpoints::{
    check::check, download::download, head::head, health::health, icon::icon, meta::meta,
    node::node, upload::upload,
};
use tokio::sync::Semaphore;
use tool_repository::ToolRepository;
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

/// How often one client may call each group of routes.
#[derive(Clone, Copy, Debug)]
pub struct RateLimit {
    pub burst: u32,
    pub every: Duration,
}

#[derive(Clone, Debug)]
pub struct Config {
    /// The tool's hash is appended to this to make its install link.
    pub install_url_prefix: String,
    pub endpoint_id: String,
    pub uploads: RateLimit,
    pub checks: RateLimit,
    pub reads: RateLimit,
    /// Checks run rules: at most this many at once, beyond that `503`.
    pub concurrent_checks: usize,
    pub request_timeout: Duration,
}

impl Config {
    pub fn new(endpoint_id: String) -> Self {
        Config {
            install_url_prefix: "https://einesdebutxaca.cat/install?tool=".to_string(),
            endpoint_id,
            uploads: RateLimit {
                burst: 5,
                every: Duration::from_secs(60),
            },
            checks: RateLimit {
                burst: 20,
                every: Duration::from_secs(5),
            },
            reads: RateLimit {
                burst: 60,
                every: Duration::from_millis(100),
            },
            concurrent_checks: std::thread::available_parallelism().map_or(1, |n| n.get()),
            request_timeout: Duration::from_secs(10),
        }
    }
}

#[derive(Clone)]
struct AppState {
    repository: Arc<ToolRepository>,
    config: Arc<Config>,
    check_slots: Arc<Semaphore>,
}

/// The HTTP API agents and browsers use. The app talks to the same
/// repository over iroh instead.
pub fn router(repository: Arc<ToolRepository>, config: Config) -> Router {
    let max_body = repository.policy().max_tool_bytes as usize;
    let state = AppState {
        repository,
        check_slots: Arc::new(Semaphore::new(config.concurrent_checks.max(1))),
        config: Arc::new(config.clone()),
    };
    let uploads = Router::new()
        .route("/tools", post(upload))
        .layer(limited(config.uploads));
    let checks = Router::new()
        .route("/check", post(check))
        .layer(limited(config.checks));
    let reads = Router::new()
        .route("/tools/{hash}", get(download).head(head))
        .route("/tools/{hash}/meta", get(meta))
        .route("/tools/{hash}/icon", get(icon))
        .route("/node", get(node))
        .layer(limited(config.reads));
    Router::new()
        .merge(uploads)
        .merge(checks)
        .merge(reads)
        .route("/health", get(health))
        .layer(DefaultBodyLimit::max(max_body))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            config.request_timeout,
        ))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods([
                    axum::http::Method::GET,
                    axum::http::Method::HEAD,
                    axum::http::Method::POST,
                ])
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

/// Lets the lowest-scoring tools go if the store is over its high watermark.
pub async fn evict(repository: &ToolRepository) {
    match repository.evict().await {
        Ok(evicted) if !evicted.is_empty() => {
            tracing::info!(count = evicted.len(), "evicted tools")
        }
        Ok(_) => {}
        Err(error) => tracing::error!("eviction failed: {error:#}"),
    }
}

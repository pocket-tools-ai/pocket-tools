mod client_ip;

use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
pub use client_ip::{ClientIp, ClientIpSource};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::Semaphore;
use tool::ToolBundle;
use tool_repository::{AddError, Report, StoredTool, ToolRepository};
use tower_governor::{GovernorLayer, governor::GovernorConfigBuilder};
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
    pub client_ip: ClientIpSource,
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
            client_ip: ClientIpSource::Peer,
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
        .layer(limited(config.uploads, config.client_ip));
    let checks = Router::new()
        .route("/check", post(check))
        .layer(limited(config.checks, config.client_ip));
    let reads = Router::new()
        .route("/tools/{hash}", get(download).head(head))
        .route("/tools/{hash}/meta", get(meta))
        .route("/tools/{hash}/icon", get(icon))
        .route("/node", get(node))
        .layer(limited(config.reads, config.client_ip));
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
    source: ClientIpSource,
) -> GovernorLayer<ClientIp, governor::middleware::NoOpMiddleware, axum::body::Body> {
    let config = GovernorConfigBuilder::default()
        .period(limit.every)
        .burst_size(limit.burst)
        .key_extractor(ClientIp(source))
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

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        tracing::error!("{error:#}");
        ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "something went wrong".to_string(),
        )
    }
}

fn busy() -> ApiError {
    ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "too many tools are being checked right now: try again in a moment".to_string(),
    )
}

#[derive(Deserialize)]
struct CheckQuery {
    seed: Option<u32>,
}

/// Every check an upload runs, storing nothing: what agents loop on while
/// they build a tool.
async fn check(
    State(state): State<AppState>,
    Query(query): Query<CheckQuery>,
    body: Bytes,
) -> Result<Json<Report>, ApiError> {
    let permit = state
        .check_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| busy())?;
    let repository = state.repository.clone();
    let report = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        repository.check(&body, query.seed.unwrap_or(1))
    })
    .await
    .map_err(anyhow::Error::from)?;
    Ok(Json(report))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Uploaded {
    hash: String,
    install_url: String,
    tool: StoredTool,
    report: Report,
}

async fn upload(State(state): State<AppState>, body: Bytes) -> Result<Response, ApiError> {
    let _permit = state
        .check_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| busy())?;
    let added = match state.repository.add(body).await {
        Ok(added) => added,
        Err(error @ AddError::TooLarge { .. }) => {
            return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE, error.to_string()));
        }
        Err(AddError::Refused(report)) => {
            return Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(report)).into_response());
        }
        Err(AddError::Internal(error)) => return Err(error.into()),
    };
    if added.new {
        let repository = state.repository.clone();
        tokio::spawn(async move { evict(&repository).await });
    }
    let status = if added.new {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    let answer = Uploaded {
        install_url: format!("{}{}", state.config.install_url_prefix, added.tool.hash),
        hash: added.tool.hash.clone(),
        tool: added.tool,
        report: added.report,
    };
    Ok((status, Json(answer)).into_response())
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

fn stored(state: &AppState, hash: &str) -> Result<StoredTool, ApiError> {
    let not_found = || {
        ApiError(
            StatusCode::NOT_FOUND,
            "no tool with that hash here".to_string(),
        )
    };
    if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(not_found());
    }
    state
        .repository
        .stored(&hash.to_ascii_lowercase())?
        .ok_or_else(not_found)
}

async fn head(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> Result<StatusCode, ApiError> {
    stored(&state, &hash)?;
    Ok(StatusCode::OK)
}

async fn download(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> Result<Response, ApiError> {
    let tool = stored(&state, &hash)?;
    let bytes = state.repository.bytes(&tool.hash).await?.ok_or_else(|| {
        ApiError(
            StatusCode::NOT_FOUND,
            "no tool with that hash here".to_string(),
        )
    })?;
    state
        .repository
        .record(&tool.hash, tool_repository::EventKind::Download)?;
    let name = tool.manifest["name"].as_str().unwrap_or("tool");
    let headers = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/zip"),
        ),
        (header::CONTENT_DISPOSITION, attachment(name)),
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        ),
        (header::ETAG, quoted(&tool.hash)),
    ];
    Ok((headers, bytes).into_response())
}

/// A download named after the tool, keeping only characters any file system
/// takes.
fn attachment(name: &str) -> HeaderValue {
    let safe: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let safe = if safe.trim().is_empty() {
        "tool".to_string()
    } else {
        safe.trim().to_string()
    };
    HeaderValue::from_str(&format!("attachment; filename=\"{safe}.tool\"")).unwrap_or(
        HeaderValue::from_static("attachment; filename=\"tool.tool\""),
    )
}

fn quoted(hash: &str) -> HeaderValue {
    HeaderValue::from_str(&format!("\"{hash}\"")).expect("a hex hash is a valid header")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    hash: String,
    name: String,
    manifest: serde_json::Value,
    size: u64,
    uploaded_at: u64,
    downloads: u64,
    icon_url: String,
    endpoint_id: String,
}

async fn meta(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> Result<Json<Meta>, ApiError> {
    let tool = stored(&state, &hash)?;
    Ok(Json(Meta {
        name: tool.manifest["name"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        downloads: state.repository.downloads(&tool.hash)?,
        icon_url: format!("/tools/{}/icon", tool.hash),
        endpoint_id: state.config.endpoint_id.clone(),
        hash: tool.hash,
        manifest: tool.manifest,
        size: tool.size,
        uploaded_at: tool.uploaded_at,
    }))
}

/// The tool's icon, for the install page. Served so that an SVG cannot run
/// anything on this origin.
async fn icon(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> Result<Response, ApiError> {
    let tool = stored(&state, &hash)?;
    let not_found = || ApiError(StatusCode::NOT_FOUND, "this tool has no icon".to_string());
    let zip = state
        .repository
        .bytes(&tool.hash)
        .await?
        .ok_or_else(not_found)?;
    let bundle = ToolBundle::from_zip(&zip, state.repository.policy().max_unpacked_bytes)
        .map_err(anyhow::Error::from)?;
    let path = tool.manifest["icon"].as_str().unwrap_or_default();
    let contents = bundle.files().get(path).ok_or_else(not_found)?.clone();
    let headers = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static(content_type(path)),
        ),
        (
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'"),
        ),
        (
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ),
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        ),
    ];
    Ok((headers, contents).into_response())
}

fn content_type(path: &str) -> &'static str {
    match path
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "application/octet-stream",
    }
}

/// The iroh endpoint the app fetches tools from and pushes them to.
async fn node(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "endpointId": state.config.endpoint_id }))
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

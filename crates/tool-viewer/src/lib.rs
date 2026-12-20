//! The tool viewer: what a shared tool's link opens on a phone or computer
//! without the app. The link is the same one the app opens when it is
//! installed; without it, the browser gets here, and sees the tool itself,
//! live, as someone with the app sees it, and can only look.
//!
//! It runs the tool the way the app does: a node of the tool's network,
//! `tool-node`, which syncs the tool's topics in the open from the relay and
//! judges every operation by the tool's rules, and the tool's own files in a
//! sandboxed frame. Only the bridge between the two is new: the frame's
//! calls reach the node over a WebSocket, and every call that would write
//! is refused, for the page around the frame to offer the app instead.
//!
//! Nothing here is the only copy of anything: the tool's bundle, its
//! operations and its blobs all come from the relay, and the viewer's own
//! key writes nothing. Its data folder can be deleted at any time; the next
//! visit to each tool syncs it again.

mod page;
mod read_only;
mod socket;
mod viewers;

use std::{path::PathBuf, sync::Arc, time::Duration};

use axum::{
    Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use tool::NetworkId;
use tool_node::{RelayUrl, Relays};
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};
use tower_http::{catch_panic::CatchPanicLayer, trace::TraceLayer};

pub use read_only::{NEEDS_THE_APP, ReadOnly, read_only};

/// The bundle a link names. Typed out by hand, a link may come in capitals,
/// which the app takes too.
fn bundle_in(named: &str) -> Option<tool::BundleHash> {
    named.to_ascii_lowercase().parse().ok()
}
pub use viewers::{ViewError, Viewers, credentials_in};

/// How the viewer runs.
pub struct Config {
    /// Everything the viewer keeps, all of it fetched again if lost: the
    /// tools' bundles, their operations and their blobs, and its own key.
    pub data_dir: PathBuf,
    /// Where the viewer answers, as browsers reach it, with no trailing
    /// slash: `https://eina.einesdebutxaca.cat`. A tool's files may load
    /// only from its own folder here.
    pub public_url: String,
    /// The website that says what Eines de Butxaca is and where to get it.
    pub app_site: String,
    pub relays: Relays,
    /// The iroh relay the app's devices home on, to reach them directly.
    pub iroh_relay: Option<RelayUrl>,
    /// Where the files that let the app open these links live
    /// (`assetlinks.json`, `apple-app-site-association`).
    pub well_known_dir: Option<PathBuf>,
    pub limits: Limits,
}

/// How much the viewer takes on for people nobody knows.
#[derive(Clone, Debug)]
pub struct Limits {
    /// How long a tool's node keeps running once nobody is looking at it.
    pub idle: Duration,
    /// How long a tool's operations stay once nobody has looked at it: the
    /// next visit after that syncs it from nothing.
    pub retention: Duration,
    /// How long to wait for the author's versions to show that the link
    /// names one of them.
    pub versions_patience: Duration,
    /// How many tools' nodes may run at once.
    pub open_tools: usize,
    /// How many topics one page of a tool may have the viewer sync. A
    /// tool's node lets go of them all as it closes, so what it syncs is
    /// what its pages read now.
    pub topics_per_page: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            idle: Duration::from_secs(10 * 60),
            retention: Duration::from_secs(7 * 24 * 60 * 60),
            versions_patience: Duration::from_secs(30),
            open_tools: 64,
            topics_per_page: 64,
        }
    }
}

#[derive(Clone)]
struct AppState {
    viewers: Viewers,
    config: Arc<Config>,
}

/// The viewer's routes, with its upkeep running: idle tools close, and
/// what nobody looked at for long is let go.
pub async fn router(config: Config) -> anyhow::Result<(Router, Viewers)> {
    let config = Arc::new(config);
    let viewers = Viewers::open(&config).await?;
    viewers.keep_up();
    let state = AppState {
        viewers: viewers.clone(),
        config,
    };
    // Each socket may open a tool's node, the costly part: each address
    // opens so many.
    let sockets = Router::new()
        .route("/__socket/{bundle}", get(socket::upgrade))
        .layer(sockets_limited());
    let router = Router::new()
        .merge(sockets)
        .route("/", get(home))
        .route("/health", get(async || "ok"))
        .route("/.well-known/{file}", get(well_known))
        .route("/__viewer/{file}", get(page::asset))
        .route("/__tool/{network}/{*path}", get(tool_file))
        // Where inside the tool goes after a `#`, which browsers keep to
        // themselves: the path names the tool alone, maybe typed with a
        // slash after it.
        .route("/{bundle}", get(page::host))
        .route("/{bundle}/", get(page::host))
        .layer(CatchPanicLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state);
    Ok((router, viewers))
}

fn sockets_limited()
-> GovernorLayer<SmartIpKeyExtractor, governor::middleware::NoOpMiddleware, axum::body::Body> {
    // SmartIpKeyExtractor trusts the leftmost X-Forwarded-For address. That is
    // safe only behind exactly one proxy that overwrites the header, as Caddy
    // does by default, with the HTTP port reachable by nobody else.
    let config = GovernorConfigBuilder::default()
        .period(Duration::from_secs(2))
        .burst_size(30)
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

async fn home(State(state): State<AppState>) -> Redirect {
    Redirect::temporary(&state.config.app_site)
}

/// The files that let the app open these links when it is installed. They
/// name the app's signing key, which only its builds know, so they are
/// handed to the viewer rather than kept with it.
async fn well_known(State(state): State<AppState>, Path(file): Path<String>) -> Response {
    const SERVED: [&str; 2] = ["assetlinks.json", "apple-app-site-association"];
    let Some(dir) = &state.config.well_known_dir else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !SERVED.contains(&file.as_str()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match tokio::fs::read(dir.join(&file)).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/json")], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// A file of a tool someone is looking at, as the app serves it: with the
/// policy that keeps the tool to its own folder.
async fn tool_file(
    State(state): State<AppState>,
    Path((network, path)): Path<(String, String)>,
) -> Response {
    let Ok(network) = network.parse::<NetworkId>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(asked) = tool_frame::Asked::parse(&path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let found = state.viewers.find(network, &asked).await;
    let folder_url = format!("{}/__tool/{network}/", state.config.public_url);
    tool_frame::serve(&folder_url, "", &asked, found)
        .map(axum::body::Body::from)
        .into_response()
}

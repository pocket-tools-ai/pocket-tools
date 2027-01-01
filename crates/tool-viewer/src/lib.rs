//! What a shared tool's link opens without the app: the tool itself, live and
//! read-only, run by a node as in the app.

mod open_tools;
mod page;
mod read_only;
mod socket;

use std::{path::PathBuf, sync::Arc, time::Duration};

use axum::{
    Router,
    extract::{Path, RawQuery, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use tokio::sync::Semaphore;
use tool::{InviteCode, ToolId};
use tool_node::{RelayUrl, Relays};
use tool_relay::InviteLinks;
use tower_governor::{
    GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor,
};
use tower_http::{catch_panic::CatchPanicLayer, trace::TraceLayer};

pub use open_tools::{OpenTools, ViewError, credentials_in};
pub use read_only::{NEEDS_THE_APP, ReadOnlyAnswer, decide_for_viewer};
pub use socket::{LINK_LEADS_NOWHERE, NEWER_VERSION};

pub struct Config {
    /// Can be deleted at any time: all of it is fetched again.
    pub data_dir: PathBuf,
    /// As browsers reach it, with no trailing slash. The first is where a
    /// request to none of them is answered as if it came.
    pub public_urls: Vec<String>,
    /// The website that says what the app is and where to get it, one for each
    /// of `public_urls` in the same order, so a visitor stays on the name
    /// they came by. No trailing slash.
    pub app_sites: Vec<String>,
    pub relays: Relays,
    pub invite_links: Arc<dyn InviteLinks>,
    pub iroh_relay: Option<RelayUrl>,
    pub well_known_dir: Option<PathBuf>,
    pub limits: Limits,
}

impl Config {
    /// Which of its addresses the browser asked for: the page and the tool's
    /// files stay under it, so the address bar keeps it.
    pub fn public_url_asked(&self, headers: &HeaderMap) -> &str {
        public_url_asked(&self.public_urls, headers)
    }

    pub fn app_site_asked(&self, headers: &HeaderMap) -> &str {
        app_site_asked(&self.public_urls, &self.app_sites, headers)
    }
}

fn app_site_asked<'a>(
    public_urls: &[String],
    app_sites: &'a [String],
    headers: &HeaderMap,
) -> &'a str {
    app_sites
        .get(address_asked(public_urls, headers))
        .or(app_sites.first())
        .map_or("", String::as_str)
}

fn public_url_asked<'a>(public_urls: &'a [String], headers: &HeaderMap) -> &'a str {
    public_urls
        .get(address_asked(public_urls, headers))
        .map_or("", String::as_str)
}

/// A request to none of them is answered as if it came to the first.
fn address_asked(public_urls: &[String], headers: &HeaderMap) -> usize {
    let asked = headers
        .get(header::HOST)
        .and_then(|host| host.to_str().ok());
    let host_of = |url: &str| {
        url.split_once("://")
            .map_or(url, |(_, host)| host)
            .to_string()
    };
    public_urls
        .iter()
        .position(|url| asked == Some(host_of(url).as_str()))
        .unwrap_or(0)
}

#[derive(Clone, Debug)]
pub struct Limits {
    /// How long a tool's node runs once nobody looks at it.
    pub close_node_after: Duration,
    /// How long a tool's operations stay once nobody looks at it.
    pub delete_data_after: Duration,
    pub versions_timeout: Duration,
    /// How long a page left open may go on after its link is reset.
    pub check_link_every: Duration,
    pub max_open_tools: usize,
    pub topics_per_page: usize,
    /// Of all the pages: each takes a thread and up to 64 MB.
    pub queries_at_once: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            close_node_after: Duration::from_secs(10 * 60),
            delete_data_after: Duration::from_secs(7 * 24 * 60 * 60),
            versions_timeout: Duration::from_secs(30),
            check_link_every: Duration::from_secs(10),
            max_open_tools: 64,
            topics_per_page: 64,
            queries_at_once: 4,
        }
    }
}

#[derive(Clone)]
struct AppState {
    open_tools: OpenTools,
    config: Arc<Config>,
    turns_to_query: Arc<Semaphore>,
}

pub async fn router(config: Config) -> anyhow::Result<(Router, OpenTools)> {
    let config = Arc::new(config);
    let open_tools = OpenTools::open(&config).await?;
    open_tools.start_looking_after_open_tools();
    let state = AppState {
        open_tools: open_tools.clone(),
        turns_to_query: Arc::new(Semaphore::new(config.limits.queries_at_once)),
        config,
    };
    // Each socket may open a tool's node, the costly part.
    let sockets = Router::new()
        .route("/__socket/{invite_code}", get(socket::upgrade))
        .layer(sockets_limited());
    let router = Router::new()
        .merge(sockets)
        .route("/", get(home))
        .route("/health", get(async || "ok"))
        .route("/.well-known/{file}", get(well_known))
        .route("/__viewer/{file}", get(page::asset))
        .route("/__tool/{tool_id}/{*path}", get(tool_file))
        // Where inside the tool goes after a `#`, which browsers don't send.
        .route("/{invite_code}", get(page::host))
        .route("/{invite_code}/", get(page::host))
        .layer(CatchPanicLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state);
    Ok((router, open_tools))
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

fn invite_code_in(named: &str) -> Option<InviteCode> {
    InviteCode::from_link_name(named)
}

async fn home(State(state): State<AppState>, headers: HeaderMap) -> Redirect {
    Redirect::temporary(state.config.app_site_asked(&headers))
}

/// They name the app's signing key, which only its builds know, so they are handed
/// to the viewer, not built into it.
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

async fn tool_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
    Path((tool_id, path)): Path<(String, String)>,
) -> Response {
    let Ok(tool_id) = tool_id.parse::<ToolId>() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(request) = tool_frame::FolderRequest::parse(&path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let preferred = tool_frame::preferred_languages(query.as_deref());
    let open_tools = &state.open_tools;
    let found = open_tools
        .read_folder_file(tool_id, &request, &preferred)
        .await;
    let folder_url = format!(
        "{}/__tool/{tool_id}/",
        state.config.public_url_asked(&headers)
    );
    tool_frame::serve(&folder_url, "", &request, &preferred, found)
        .map(axum::body::Body::from)
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking(host: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, host.parse().unwrap());
        headers
    }

    #[test]
    fn each_address_is_answered_under_itself_and_any_other_under_the_first() {
        let urls = [
            "https://tool.pockettools.ai".to_string(),
            "https://eina.einesdebutxaca.cat".to_string(),
        ];
        let asked = |host: &str| public_url_asked(&urls, &asking(host));
        assert_eq!(
            asked("eina.einesdebutxaca.cat"),
            "https://eina.einesdebutxaca.cat"
        );
        assert_eq!(asked("tool.pockettools.ai"), "https://tool.pockettools.ai");
        assert_eq!(asked("example.com"), "https://tool.pockettools.ai");
        assert_eq!(
            public_url_asked(&urls, &HeaderMap::new()),
            "https://tool.pockettools.ai"
        );
    }

    #[test]
    fn each_address_leads_to_its_own_site_and_any_other_to_the_first() {
        let urls = [
            "https://tool.pockettools.ai".to_string(),
            "https://eina.einesdebutxaca.cat".to_string(),
        ];
        let sites = [
            "https://pockettools.ai".to_string(),
            "https://einesdebutxaca.cat".to_string(),
        ];
        let asked = |host: &str| app_site_asked(&urls, &sites, &asking(host));
        assert_eq!(
            asked("eina.einesdebutxaca.cat"),
            "https://einesdebutxaca.cat"
        );
        assert_eq!(asked("tool.pockettools.ai"), "https://pockettools.ai");
        assert_eq!(asked("example.com"), "https://pockettools.ai");
    }
}

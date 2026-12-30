use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};

use crate::{AppState, invite_code_in};

const PAGE: &str = include_str!("../page/index.html");
const HOST_JS: &str = include_str!("../page/host.js");
const HOST_CSS: &str = include_str!("../page/host.css");
// Bundled from the interface's Framework7 by `just viewer-framework7`.
const FRAMEWORK7_JS: &str = include_str!("../page/framework7.min.js");
const FRAMEWORK7_CSS: &str = include_str!("../page/framework7.min.css");

/// The socket is named outright: not every browser takes `'self'` to cover it.
/// Styles are `'unsafe-inline'` for the `<style>` Framework7 adds.
fn page_policy(public_url: &str) -> String {
    let socket = public_url.replacen("http", "ws", 1);
    format!(
        "default-src 'self'; style-src 'self' 'unsafe-inline'; connect-src 'self' {socket}/__socket/; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    )
}

fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(crate) async fn host(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(invite_code): Path<String>,
) -> Response {
    if invite_code_in(&invite_code).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let download_page = format!("{}/download/", state.config.app_site_asked(&headers));
    let page = PAGE.replace("{{DOWNLOAD_PAGE}}", &attribute(&download_page));
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (
                header::CONTENT_SECURITY_POLICY,
                page_policy(state.config.public_url_asked(&headers)).as_str(),
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        page,
    )
        .into_response()
}

pub(crate) async fn asset(Path(file): Path<String>) -> Response {
    let (contents, mime) = match file.as_str() {
        "host.js" => (HOST_JS, "text/javascript"),
        "host.css" => (HOST_CSS, "text/css"),
        "framework7.min.js" => (FRAMEWORK7_JS, "text/javascript"),
        "framework7.min.css" => (FRAMEWORK7_CSS, "text/css"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(header::CONTENT_TYPE, mime)], contents).into_response()
}

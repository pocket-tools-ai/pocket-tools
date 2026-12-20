//! The page a link opens without the app: the tool in a sandboxed frame,
//! as in the app, and Framework7's dialog, as the app's, that offers the
//! app when the tool tries to write.

use axum::{
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};

use crate::{AppState, bundle_in};

const PAGE: &str = include_str!("../page/index.html");
const HOST_JS: &str = include_str!("../page/host.js");
const HOST_CSS: &str = include_str!("../page/host.css");
// Bundled from the interface's Framework7 by `just viewer-framework7`.
const FRAMEWORK7_JS: &str = include_str!("../page/framework7.min.js");
const FRAMEWORK7_CSS: &str = include_str!("../page/framework7.min.css");

/// The page may load its own files, frame the tool's folder and reach its
/// socket; the tool's own policy keeps the tool to that folder. The socket
/// is named outright: not every browser takes `'self'` to cover it.
/// Framework7 sets the theme's colours in a `<style>` of its own.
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

/// The page of the tool whose bundle the link names. Where inside it, after
/// the `#`, is the page's to read. The tool itself is opened once the page
/// asks.
pub(crate) async fn host(State(state): State<AppState>, Path(bundle): Path<String>) -> Response {
    if bundle_in(&bundle).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let page = PAGE.replace("{{APP_SITE}}", &attribute(&state.config.app_site));
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (
                header::CONTENT_SECURITY_POLICY,
                page_policy(&state.config.public_url).as_str(),
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        page,
    )
        .into_response()
}

/// The page's own script and style.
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

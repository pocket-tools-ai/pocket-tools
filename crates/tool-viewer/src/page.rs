//! The page a link opens without the app: the tool in a sandboxed frame,
//! as in the app, with a strip that says how to take part, and the dialog
//! that offers the app when the tool tries to write.

use axum::{
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use tool::BundleHash;

use crate::AppState;

const PAGE: &str = include_str!("../page/index.html");
const HOST_JS: &str = include_str!("../page/host.js");
const HOST_CSS: &str = include_str!("../page/host.css");

/// The page may load its own files, frame the tool's folder and reach its
/// socket; the tool's own policy keeps the tool to that folder. The socket
/// is named outright: not every browser takes `'self'` to cover it.
fn page_policy(public_url: &str) -> String {
    let socket = public_url.replacen("http", "ws", 1);
    format!(
        "default-src 'self'; connect-src 'self' {socket}/__socket/; img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
    )
}

fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The page of the tool whose bundle the link names, at whatever route
/// inside it follows. The tool itself is opened once the page asks.
pub(crate) async fn host(State(state): State<AppState>, Path(path): Path<Vec<String>>) -> Response {
    let named = path
        .first()
        .and_then(|bundle| bundle.parse::<BundleHash>().ok());
    if named.is_none() {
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
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(header::CONTENT_TYPE, mime)], contents).into_response()
}

use axum::{
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use tool::ToolBundle;

use super::stored;
use crate::{AppState, api_error::ApiError};

/// The tool's icon, for the install page. Served so that an SVG cannot run
/// anything on this origin.
pub(crate) async fn icon(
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

use axum::{
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};

use super::stored;
use crate::{AppState, api_error::ApiError};

pub(crate) async fn download(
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

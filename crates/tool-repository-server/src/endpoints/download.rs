use axum::{
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use tool::{Manifest, ToolBundle};

use crate::{AppState, api_error::ApiError};

pub(crate) async fn download(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> Result<Response, ApiError> {
    let not_found = || {
        ApiError(
            StatusCode::NOT_FOUND,
            "no tool with that hash here".to_string(),
        )
    };
    if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(not_found());
    }
    let hash = hash.to_ascii_lowercase();
    let bytes = state.repository.bytes(&hash).await?.ok_or_else(not_found)?;
    state.usage.record_download(&hash)?;
    let name = tool_name(&bytes, state.repository.policy().max_unpacked_bytes);
    let headers = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/zip"),
        ),
        (header::CONTENT_DISPOSITION, attachment(&name)),
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        ),
        (header::ETAG, quoted(&hash)),
    ];
    Ok((headers, bytes).into_response())
}

fn tool_name(zip: &[u8], max_unpacked_bytes: u64) -> String {
    ToolBundle::from_zip(zip, max_unpacked_bytes)
        .ok()
        .and_then(|bundle| {
            let manifest = bundle.files().get("manifest.json")?;
            serde_json::from_slice::<Manifest>(manifest).ok()
        })
        .map_or_else(|| "tool".to_string(), |manifest| manifest.name)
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

pub(crate) mod check;
pub(crate) mod download;
pub(crate) mod head;
pub(crate) mod health;
pub(crate) mod icon;
pub(crate) mod meta;
pub(crate) mod node;
pub(crate) mod upload;

use axum::http::StatusCode;
use tool_repository::StoredTool;

use crate::{AppState, api_error::ApiError};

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

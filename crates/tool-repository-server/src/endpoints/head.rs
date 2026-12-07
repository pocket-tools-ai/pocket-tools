use axum::{
    extract::{Path, State},
    http::StatusCode,
};

use super::stored;
use crate::{AppState, api_error::ApiError};

pub(crate) async fn head(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> Result<StatusCode, ApiError> {
    stored(&state, &hash)?;
    Ok(StatusCode::OK)
}

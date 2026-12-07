use crate::report::Report;
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
};
use serde::Deserialize;

use crate::{AppState, api_error::ApiError};

#[derive(Deserialize)]
pub(crate) struct CheckQuery {
    seed: Option<u32>,
}

/// Every check an upload runs, keeping nothing: what agents loop on while
/// they build a tool.
pub(crate) async fn check(
    State(state): State<AppState>,
    Query(query): Query<CheckQuery>,
    body: Bytes,
) -> Result<Json<Report>, ApiError> {
    Ok(Json(state.check(body, query.seed.unwrap_or(1)).await?))
}

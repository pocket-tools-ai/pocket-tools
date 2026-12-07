use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
};
use serde::Deserialize;
use tool_checks::Report;

use crate::{AppState, api_error::ApiError};

#[derive(Deserialize)]
pub(crate) struct CheckQuery {
    seed: Option<u32>,
}

/// Every check an upload runs, storing nothing: what agents loop on while
/// they build a tool.
pub(crate) async fn check(
    State(state): State<AppState>,
    Query(query): Query<CheckQuery>,
    body: Bytes,
) -> Result<Json<Report>, ApiError> {
    let report = state
        .repository
        .check(body, query.seed.unwrap_or(1))
        .await?;
    Ok(Json(report))
}

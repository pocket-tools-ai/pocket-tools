use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
};
use serde::Deserialize;
use tool_repository::Report;

use crate::{
    AppState,
    api_error::{ApiError, busy},
};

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
    let permit = state
        .check_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| busy())?;
    let repository = state.repository.clone();
    let report = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        repository.check(&body, query.seed.unwrap_or(1))
    })
    .await
    .map_err(anyhow::Error::from)?;
    Ok(Json(report))
}

use axum::{Json, extract::State};
use serde_json::json;

use crate::AppState;

/// Also says which iroh endpoint the app fetches tools from and pushes them to.
pub(crate) async fn health(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "status": "ok", "endpointId": state.config.endpoint_id }))
}

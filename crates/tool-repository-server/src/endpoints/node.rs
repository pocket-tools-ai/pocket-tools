use axum::{Json, extract::State};
use serde_json::json;

use crate::AppState;

/// The iroh endpoint the app fetches tools from and pushes them to.
pub(crate) async fn node(State(state): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "endpointId": state.config.endpoint_id }))
}

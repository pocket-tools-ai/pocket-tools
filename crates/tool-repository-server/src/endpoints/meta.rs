use axum::{
    Json,
    extract::{Path, State},
};
use serde::Serialize;

use super::stored;
use crate::{AppState, api_error::ApiError};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Meta {
    hash: String,
    name: String,
    manifest: serde_json::Value,
    size: u64,
    uploaded_at: u64,
    downloads: u64,
    icon_url: String,
    endpoint_id: String,
}

pub(crate) async fn meta(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> Result<Json<Meta>, ApiError> {
    let tool = stored(&state, &hash)?;
    Ok(Json(Meta {
        name: tool.manifest["name"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        downloads: state.repository.downloads(&tool.hash)?,
        icon_url: format!("/tools/{}/icon", tool.hash),
        endpoint_id: state.config.endpoint_id.clone(),
        hash: tool.hash,
        manifest: tool.manifest,
        size: tool.size,
        uploaded_at: tool.uploaded_at,
    }))
}

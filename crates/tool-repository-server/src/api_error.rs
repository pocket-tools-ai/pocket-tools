use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("too many tools are being checked right now: try again in a moment")]
pub(crate) struct Busy;

pub(crate) struct ApiError(pub StatusCode, pub String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        tracing::error!("{error:#}");
        ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "something went wrong".to_string(),
        )
    }
}

impl From<Busy> for ApiError {
    fn from(busy: Busy) -> Self {
        ApiError(StatusCode::SERVICE_UNAVAILABLE, busy.to_string())
    }
}

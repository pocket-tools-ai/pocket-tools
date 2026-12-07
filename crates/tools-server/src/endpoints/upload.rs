use crate::report::Report;
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{AppState, api_error::ApiError};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Uploaded {
    hash: String,
    install_url: String,
    report: Report,
}

/// Checks the tool and, if it passes, hands it to the mailbox, where phones
/// fetch it by its hash for as long as the mailbox keeps blobs.
pub(crate) async fn upload(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Response, ApiError> {
    let report = state.check(body.clone(), 1).await?;
    if !report.valid {
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(report)).into_response());
    }
    let hash = blake3::hash(&body).to_hex().to_string();
    state
        .http
        .post(format!("{}/blobs/upload", state.config.mailbox_url))
        .body(body)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| anyhow::anyhow!("the mailbox did not take the tool: {error}"))?;
    let answer = Uploaded {
        install_url: format!("{}{}", state.config.install_url_prefix, hash),
        hash,
        report,
    };
    Ok((StatusCode::OK, Json(answer)).into_response())
}

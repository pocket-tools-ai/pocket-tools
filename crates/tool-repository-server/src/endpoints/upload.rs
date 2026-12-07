use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use tool_checks::Report;
use tool_repository::{AddError, StoredTool};

use crate::{
    AppState,
    api_error::{ApiError, busy},
    evict,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Uploaded {
    hash: String,
    install_url: String,
    tool: StoredTool,
    report: Report,
}

pub(crate) async fn upload(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Response, ApiError> {
    let _permit = state
        .check_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| busy())?;
    let added = match state.repository.add(body).await {
        Ok(added) => added,
        Err(error @ AddError::TooLarge { .. }) => {
            return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE, error.to_string()));
        }
        Err(AddError::Refused(report)) => {
            return Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(report)).into_response());
        }
        Err(AddError::Internal(error)) => return Err(error.into()),
    };
    if added.new {
        let repository = state.repository.clone();
        tokio::spawn(async move { evict(&repository).await });
    }
    let status = if added.new {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    let answer = Uploaded {
        install_url: format!("{}{}", state.config.install_url_prefix, added.tool.hash),
        hash: added.tool.hash.clone(),
        tool: added.tool,
        report: added.report,
    };
    Ok((status, Json(answer)).into_response())
}

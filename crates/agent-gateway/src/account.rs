//! Signing in, and handing over the plan a phone bought.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    ApiError, AppState,
    credits::{Plans, Purchase},
    session,
};

/// On a gateway that charges nobody there is nobody to be.
fn plans(state: &AppState) -> Result<&Plans, ApiError> {
    let free = || {
        ApiError(
            StatusCode::NOT_FOUND,
            "this gateway charges nobody: there is nothing to sign in to".to_string(),
        )
    };
    state.plans.as_deref().ok_or_else(free)
}

#[derive(Deserialize)]
pub(crate) struct SigningIn {
    /// Who signed the token: `google` or `apple`.
    provider: String,
    token: String,
}

/// Signs someone in with the token their provider signed for them in the
/// app. Answers the session their calls come with from then on.
pub(crate) async fn sign_in(
    State(state): State<AppState>,
    Json(who): Json<SigningIn>,
) -> Result<Json<Value>, ApiError> {
    let session = plans(&state)?.sign_in(&who.provider, &who.token).await?;
    Ok(Json(json!({ "session": session })))
}

/// Takes the plan a phone bought in its store, for whoever is signed in.
pub(crate) async fn purchase(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(plan): Json<Purchase>,
) -> Result<StatusCode, ApiError> {
    plans(&state)?.hand_over(session(&headers), plan).await?;
    Ok(StatusCode::NO_CONTENT)
}

//! Signing in, and handing over the plan a phone bought.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    ApiError,
    credits::{Plans, Purchase},
    error::Error,
    session,
};

/// `/session` and `/purchases`. On a gateway that charges nobody there is
/// nobody to be, and both answer so.
pub(crate) fn routes<S: Clone + Send + Sync + 'static>(plans: Option<Arc<Plans>>) -> Router<S> {
    match plans {
        Some(plans) => Router::new()
            .route("/session", post(sign_in))
            .route("/purchases", post(purchase))
            .with_state(plans),
        None => Router::new()
            .route("/session", post(charges_nobody))
            .route("/purchases", post(charges_nobody)),
    }
}

async fn charges_nobody() -> ApiError {
    ApiError(
        StatusCode::NOT_FOUND,
        "this gateway charges nobody: there is nothing to sign in to".to_string(),
    )
}

#[derive(Deserialize)]
struct SigningIn {
    /// Who signed the token: `google` or `apple`.
    provider: String,
    token: String,
}

/// Signs someone in with the token their provider signed for them in the
/// app. Answers the session their calls come with from then on.
async fn sign_in(
    State(plans): State<Arc<Plans>>,
    Json(who): Json<SigningIn>,
) -> Result<Json<Value>, ApiError> {
    let signing_in = async {
        let provider = who.provider.parse()?;
        plans.sessions.sign_in(provider, &who.token).await
    };
    let session = signing_in
        .await
        .map_err(|why: Error| ApiError(StatusCode::UNAUTHORIZED, why.to_string()))?;
    Ok(Json(json!({ "session": session })))
}

/// Takes the plan a phone bought in its store, for whoever is signed in.
async fn purchase(
    State(plans): State<Arc<Plans>>,
    headers: HeaderMap,
    Json(plan): Json<Purchase>,
) -> Result<StatusCode, ApiError> {
    plans.hand_over(session(&headers), plan).await?;
    Ok(StatusCode::NO_CONTENT)
}

//! Signing in, handing over the plan a phone bought, and what it has left.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    credits::{AccountCredits, Credits, Purchase},
    error::Error,
    refusal::Refusal,
    session,
};

/// `/session`, `/purchases` and `/credits`. On a gateway that charges
/// nobody there is nobody to be, and each answers so.
pub(crate) fn routes<S: Clone + Send + Sync + 'static>(
    plans: Option<Arc<AccountCredits>>,
) -> Router<S> {
    match plans {
        Some(plans) => Router::new()
            .route("/session", post(sign_in))
            .route("/purchases", post(purchase))
            .route("/credits", get(credits))
            .with_state(plans),
        None => Router::new()
            .route("/session", post(charges_nobody))
            .route("/purchases", post(charges_nobody))
            .route("/credits", get(charges_nobody)),
    }
}

async fn charges_nobody() -> Refusal {
    Refusal::ChargesNobody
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
    State(plans): State<Arc<AccountCredits>>,
    Json(who): Json<SigningIn>,
) -> Result<Json<Value>, Refusal> {
    let signing_in = async {
        let provider = who.provider.parse()?;
        plans.sessions.sign_in(provider, &who.token).await
    };
    let session = signing_in.await.map_err(|why: Error| match why {
        // The signer's keys could not be fetched: the phone is not to take
        // that for a sign-in of its own that went wrong.
        Error::Http(_) | Error::Json(_) => {
            tracing::warn!("a signer's keys could not be fetched: {why}");
            Refusal::SignersUnreachable
        }
        why => {
            tracing::info!("a sign-in was not taken: {why}");
            Refusal::SignInNotTaken
        }
    })?;
    Ok(Json(json!({ "session": session })))
}

/// Takes the plan a phone bought in its store, for whoever is signed in.
async fn purchase(
    State(plans): State<Arc<AccountCredits>>,
    headers: HeaderMap,
    Json(plan): Json<Purchase>,
) -> Result<StatusCode, Refusal> {
    plans.register_purchase(session(&headers), plan).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn credits(
    State(plans): State<Arc<AccountCredits>>,
    headers: HeaderMap,
) -> Result<Json<Credits>, Refusal> {
    Ok(Json(plans.credits(session(&headers)).await?))
}

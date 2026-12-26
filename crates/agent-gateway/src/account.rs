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

pub(crate) fn routes<S: Clone + Send + Sync + 'static>(
    account_credits: Option<Arc<AccountCredits>>,
) -> Router<S> {
    match account_credits {
        Some(account_credits) => Router::new()
            .route("/session", post(sign_in))
            .route("/purchases", post(purchase))
            .route("/credits", get(credits))
            .with_state(account_credits),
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
    provider: String,
    token: String,
}

async fn sign_in(
    State(account_credits): State<Arc<AccountCredits>>,
    Json(who): Json<SigningIn>,
) -> Result<Json<Value>, Refusal> {
    let signing_in = async {
        account_credits
            .sessions
            .sign_in(&who.provider, &who.token)
            .await
    };
    let session = signing_in.await.map_err(|why: Error| match why {
        // Not the phone's fault: it must not hear that its sign-in was wrong.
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

async fn purchase(
    State(account_credits): State<Arc<AccountCredits>>,
    headers: HeaderMap,
    Json(plan): Json<Purchase>,
) -> Result<StatusCode, Refusal> {
    account_credits
        .register_purchase(session(&headers), plan)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn credits(
    State(account_credits): State<Arc<AccountCredits>>,
    headers: HeaderMap,
) -> Result<Json<Credits>, Refusal> {
    Ok(Json(account_credits.credits(session(&headers)).await?))
}

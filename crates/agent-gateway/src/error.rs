use axum::http::StatusCode;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Token(#[from] jsonwebtoken::errors::Error),
    #[error(transparent)]
    ClockBeforeItsEpoch(#[from] std::time::SystemTimeError),
    #[error("{status}: {body}")]
    RevenueCatRefused { status: StatusCode, body: String },
    #[error("no plans from that store here")]
    NoPlansFromThatStore,
    #[error("nobody signs in with {0} here")]
    UnknownSignInProvider(String),
    #[error("{0} did not sign this for the app")]
    NotSignedForTheApp(&'static str),
    #[error("the signer has no such key")]
    SignerHasNoSuchKey,
    #[error("the signed URL names no talk")]
    SignedUrlNamesNoTalk,
}

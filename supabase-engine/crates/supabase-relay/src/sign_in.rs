//! A device signs in to the project with its p2panda key, through Supabase
//! Auth's Sign in with Solana: a Solana wallet's key is ed25519 and signs the
//! raw bytes of the message, as a p2panda key does, so the key written in
//! base58 is the wallet's address. Auth checks the signature and gives a
//! session whose identity is the key: what the push tables' row-level
//! security reads.

use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use chrono::{DateTime, SecondsFormat, Utc};
use p2panda::Credentials;
use p2panda_core::identity::Signer;
use reqwest::Url;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Mutex;

use crate::{SupabaseError, answered};

/// A session Auth gave, until a little before it runs out.
#[derive(Debug)]
struct Session {
    access_token: String,
    renew_after: Instant,
}

/// The device's session, signed in for at most once at a time: every tool's
/// node syncs at once when the app starts, and Auth lets an address sign in
/// only so often.
#[derive(Debug, Default)]
pub(crate) struct Sessions(Mutex<Option<Session>>);

impl Sessions {
    /// The access token of the device's session, signing in again once the
    /// last one is about to run out.
    pub(crate) async fn access_token(
        &self,
        http: &reqwest::Client,
        project: &str,
        key: &str,
        credentials: &Credentials,
    ) -> Result<String, SupabaseError> {
        let mut held = self.0.lock().await;
        if let Some(session) = held
            .as_ref()
            .filter(|session| Instant::now() < session.renew_after)
        {
            return Ok(session.access_token.clone());
        }
        let session = sign_in(http, project, key, credentials).await?;
        let token = session.access_token.clone();
        *held = Some(session);
        Ok(token)
    }

    /// Forgets the session `token` is of, which Auth turned down before it
    /// ran out here: a clock off, or the session revoked. One signed in for
    /// since stays.
    pub(crate) async fn turned_down(&self, token: &str) {
        let mut held = self.0.lock().await;
        if held
            .as_ref()
            .is_some_and(|session| session.access_token == token)
        {
            *held = None;
        }
    }
}

#[derive(Deserialize)]
struct Granted {
    access_token: String,
    expires_in: u64,
}

/// Renewed this long before Auth would turn it down.
const RENEW_EARLY: Duration = Duration::from_secs(60);

/// How long a sign-in may take: every store waits on it meanwhile.
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(30);

/// The Sign in with Solana message for `project`, the address being the
/// device's key. Auth takes the message for the URL it is signed for only if
/// that URL is allowed to redirect to (`additional_redirect_urls`) and is
/// https, or names localhost: a project on 127.0.0.1 is named as localhost.
fn message(project: &str, address: &str, issued_at: DateTime<Utc>) -> String {
    let mut uri = Url::parse(project).expect("the project's URL is a URL");
    if uri.host_str() == Some("127.0.0.1") {
        uri.set_host(Some("localhost"))
            .expect("localhost is a host");
    }
    let host = uri.host_str().unwrap_or_default();
    let domain = match uri.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_string(),
    };
    let uri = uri.as_str().trim_end_matches('/');
    // Auth keeps no nonces, so it needs only to differ between messages.
    let nonce = format!("{:x}", issued_at.timestamp_nanos_opt().unwrap_or_default());
    let issued_at = issued_at.to_rfc3339_opts(SecondsFormat::Secs, true);
    format!(
        "{domain} wants you to sign in with your Solana account:\n\
         {address}\n\
         \n\
         Sign in to eines de butxaca with this device's key.\n\
         \n\
         URI: {uri}\n\
         Version: 1\n\
         Chain ID: solana:mainnet\n\
         Nonce: {nonce}\n\
         Issued At: {issued_at}"
    )
}

/// Signs in to the project at `project` with `credentials`.
async fn sign_in(
    http: &reqwest::Client,
    project: &str,
    key: &str,
    credentials: &Credentials,
) -> Result<Session, SupabaseError> {
    let address = bs58::encode(credentials.verifying_key().as_bytes()).into_string();
    let message = message(project, &address, Utc::now());
    let signature = credentials.sign(message.as_bytes());
    let grant = http
        .post(format!("{project}/auth/v1/token?grant_type=web3"))
        .timeout(SIGN_IN_TIMEOUT)
        .header("apikey", key)
        .json(&json!({
            "chain": "solana",
            "message": message,
            "signature": BASE64.encode(signature.to_bytes()),
        }));
    let granted: Granted = answered(grant).await?.json().await?;
    Ok(Session {
        access_token: granted.access_token,
        renew_after: Instant::now()
            + Duration::from_secs(granted.expires_in).saturating_sub(RENEW_EARLY),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_project_is_signed_in_to_as_localhost() {
        let message = message("http://127.0.0.1:54321", "Addr", DateTime::UNIX_EPOCH);
        let lines: Vec<&str> = message.lines().collect();
        assert_eq!(
            lines[0],
            "localhost:54321 wants you to sign in with your Solana account:"
        );
        assert_eq!(lines[1], "Addr");
        assert!(lines.contains(&"URI: http://localhost:54321"));
        assert!(lines.contains(&"Chain ID: solana:mainnet"));
        assert!(lines.contains(&"Issued At: 1970-01-01T00:00:00Z"));
    }

    #[test]
    fn a_deployed_project_is_signed_in_to_by_its_host() {
        let message = message("https://abc.supabase.co", "Addr", DateTime::UNIX_EPOCH);
        assert!(message.starts_with("abc.supabase.co wants you to sign in"));
        assert!(message.contains("\nURI: https://abc.supabase.co\n"));
    }
}

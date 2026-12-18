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

use crate::{SupabaseError, answered_response};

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

/// Signs in to the project at `project` with `credentials`. Auth takes a
/// message only within minutes of its own time: when it turns one down as
/// out of time, the device signs again at the time the project's answer
/// gives, so a clock that is off doesn't keep it from storing.
async fn sign_in(
    http: &reqwest::Client,
    project: &str,
    key: &str,
    credentials: &Credentials,
) -> Result<Session, SupabaseError> {
    let address = bs58::encode(credentials.verifying_key().as_bytes()).into_string();
    let grant = |issued_at: DateTime<Utc>| {
        let message = message(project, &address, issued_at);
        let signature = credentials.sign(message.as_bytes());
        http.post(format!("{project}/auth/v1/token?grant_type=web3"))
            .timeout(SIGN_IN_TIMEOUT)
            .header("apikey", key)
            .json(&json!({
                "chain": "solana",
                "message": message,
                "signature": BASE64.encode(signature.to_bytes()),
            }))
            .send()
    };
    let mut answer = grant(Utc::now()).await?;
    if !answer.status().is_success()
        && let Some(theirs) = date_of(&answer)
    {
        let status = answer.status();
        let refused = answer.text().await.unwrap_or_default();
        if !out_of_time(&refused) {
            return Err(SupabaseError::Refused {
                status,
                answer: refused,
            });
        }
        answer = grant(theirs).await?;
    }
    let granted: Granted = answered_response(answer).await?.json().await?;
    Ok(Session {
        access_token: granted.access_token,
        renew_after: Instant::now()
            + Duration::from_secs(granted.expires_in).saturating_sub(RENEW_EARLY),
    })
}

/// The time the answer was given at, by its `Date` header.
fn date_of(answer: &reqwest::Response) -> Option<DateTime<Utc>> {
    let date = answer.headers().get(reqwest::header::DATE)?.to_str().ok()?;
    Some(DateTime::parse_from_rfc2822(date).ok()?.with_timezone(&Utc))
}

/// Whether Auth turned the message down for the time it was issued at.
fn out_of_time(refused: &str) -> bool {
    refused.contains("issued too long ago")
        || refused.contains("issued too far in the future")
        || refused.contains("becomes valid in the future")
        || refused.contains("is expired")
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
    fn a_refusal_for_the_time_is_told_from_others() {
        assert!(out_of_time(
            r#"{"error":"invalid_grant","error_description":"Solana message was issued too long ago"}"#
        ));
        assert!(!out_of_time(
            r#"{"error":"invalid_grant","error_description":"Signature does not match"}"#
        ));
    }

    #[test]
    fn a_deployed_project_is_signed_in_to_by_its_host() {
        let message = message("https://abc.supabase.co", "Addr", DateTime::UNIX_EPOCH);
        assert!(message.starts_with("abc.supabase.co wants you to sign in"));
        assert!(message.contains("\nURI: https://abc.supabase.co\n"));
    }
}

#[cfg(test)]
mod clock_tests {
    use chrono::Timelike;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use super::*;

    /// An Auth whose clock says `now`, taking only messages issued then.
    async fn auth_at(now: DateTime<Utc>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let project = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = vec![0; 64 * 1024];
                let read = socket.read(&mut request).await.unwrap();
                let request = String::from_utf8_lossy(&request[..read]).to_string();
                let issued = now.to_rfc3339_opts(SecondsFormat::Secs, true);
                let (status, body) = if request.contains(&format!("Issued At: {issued}")) {
                    ("200 OK", r#"{"access_token":"granted","expires_in":3600}"#)
                } else {
                    (
                        "400 Bad Request",
                        r#"{"error":"invalid_grant","error_description":"Solana message was issued too long ago"}"#,
                    )
                };
                let answer = format!(
                    "HTTP/1.1 {status}\r\nDate: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    now.to_rfc2822().replace("+0000", "GMT"),
                    body.len()
                );
                socket.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        project
    }

    #[tokio::test]
    async fn a_device_whose_clock_is_off_signs_in_at_the_projects_time() {
        let theirs = (Utc::now() - chrono::Duration::hours(3))
            .with_nanosecond(0)
            .unwrap();
        let project = auth_at(theirs).await;
        let session = sign_in(
            &reqwest::Client::new(),
            &project,
            "key",
            &Credentials::generate(),
        )
        .await
        .unwrap();
        assert_eq!(session.access_token, "granted");
    }
}

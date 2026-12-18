//! A device signs in to the project with its p2panda key, through Supabase
//! Auth's Sign in with Solana: a Solana wallet's key is ed25519 and signs the
//! raw bytes of the message, as a p2panda key does, so the key written in
//! base58 is the wallet's address. Auth checks the signature and gives a
//! session whose identity is the key: what the push tables' row-level
//! security and the store-operations function read.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use p2panda::Credentials;
use p2panda_core::identity::Signer;
use reqwest::Url;
use serde::Deserialize;
use serde_json::json;

/// A session Auth gave, until a little before it runs out.
#[derive(Clone, Debug)]
pub(crate) struct Session {
    pub access_token: String,
    renew_after: Instant,
}

impl Session {
    pub(crate) fn fresh(&self) -> bool {
        Instant::now() < self.renew_after
    }
}

#[derive(Deserialize)]
struct Granted {
    access_token: String,
    expires_in: u64,
}

/// Renewed this long before Auth would turn it down.
const RENEW_EARLY: Duration = Duration::from_secs(60);

/// The Sign in with Solana message for `project`, the address being the
/// device's key. Auth takes the message for the URL it is signed for only if
/// that URL is allowed to redirect to (`additional_redirect_urls`) and is
/// https, or names localhost: a project on 127.0.0.1 is named as localhost.
pub(crate) fn message(project: &str, address: &str, issued_at: SystemTime) -> String {
    let mut uri = Url::parse(project).expect("the project's URL is a URL");
    if uri.host_str() == Some("127.0.0.1") {
        uri.set_host(Some("localhost"))
            .expect("localhost is a host");
    }
    let domain = match uri.port() {
        Some(port) => format!("{}:{port}", uri.host_str().unwrap_or_default()),
        None => uri.host_str().unwrap_or_default().to_string(),
    };
    let uri = uri.as_str().trim_end_matches('/');
    // Auth keeps no nonces, so it needs only to differ between messages.
    let nonce = format!(
        "{:x}",
        issued_at
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let issued_at = rfc3339(issued_at);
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

/// The device's key as a Solana address.
pub(crate) fn address(credentials: &Credentials) -> String {
    bs58::encode(credentials.verifying_key().as_bytes()).into_string()
}

/// Signs in to the project at `project` with `credentials`.
pub(crate) async fn sign_in(
    http: &reqwest::Client,
    project: &str,
    key: &str,
    credentials: &Credentials,
) -> Result<Session, crate::SupabaseError> {
    let message = message(project, &address(credentials), SystemTime::now());
    let signature = credentials.sign(message.as_bytes());
    let grant = http
        .post(format!("{project}/auth/v1/token?grant_type=web3"))
        .header("apikey", key)
        .json(&json!({
            "chain": "solana",
            "message": message,
            "signature": BASE64.encode(signature.to_bytes()),
        }));
    let granted: Granted = crate::answered(grant).await?.json().await?;
    Ok(Session {
        access_token: granted.access_token,
        renew_after: Instant::now()
            + Duration::from_secs(granted.expires_in).saturating_sub(RENEW_EARLY),
    })
}

/// `time` as RFC 3339 in UTC, to the second.
fn rfc3339(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (days, of_day) = (seconds / 86_400, seconds % 86_400);
    // Howard Hinnant's days-to-civil, from 1970-01-01.
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_written_as_rfc3339() {
        let at = UNIX_EPOCH + Duration::from_secs(1_797_590_085);
        assert_eq!(rfc3339(at), "2026-12-18T10:34:45Z");
        assert_eq!(rfc3339(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        let leap = UNIX_EPOCH + Duration::from_secs(951_782_400);
        assert_eq!(rfc3339(leap), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn a_local_project_is_signed_in_to_as_localhost() {
        let message = message("http://127.0.0.1:54321", "Addr", UNIX_EPOCH);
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
        let message = message("https://abc.supabase.co", "Addr", UNIX_EPOCH);
        assert!(message.starts_with("abc.supabase.co wants you to sign in"));
        assert!(message.contains("\nURI: https://abc.supabase.co\n"));
    }
}

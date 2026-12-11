//! Who is calling. People sign in with Google or Apple, through the
//! phone's own sheet, and the phone brings the token that sheet signed for
//! them. The gateway checks it against the keys its signer publishes, names
//! the account after the person's number there, and hands back a session of
//! its own that it signed and that runs out. Nothing is kept: a session is
//! believed for its signature.

use std::time::{Duration, Instant, UNIX_EPOCH};

use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, decode_header, encode,
    jwk::JwkSet,
};
use serde::{Deserialize, Serialize};

/// The app at someone whose tokens sign people in: Google, Apple.
#[derive(Clone, Debug)]
pub struct Issuer {
    /// What the app is called there: the tokens its sign-in gives out are
    /// for it and no other.
    pub app: String,
    /// Where they publish the keys they sign with.
    pub keys_url: String,
}

impl Issuer {
    /// `client_id` is the app's "web application" client id at Google.
    pub fn google(client_id: String) -> Self {
        Issuer {
            app: client_id,
            keys_url: "https://www.googleapis.com/oauth2/v3/certs".to_string(),
        }
    }

    /// `bundle_id` is the app's in the App Store.
    pub fn apple(bundle_id: String) -> Self {
        Issuer {
            app: bundle_id,
            keys_url: "https://appleid.apple.com/auth/keys".to_string(),
        }
    }
}

/// Who signs people in, and how the gateway's own sessions are signed.
#[derive(Clone, Debug)]
pub struct SignIn {
    /// What sessions are signed with. Another one signs everybody out.
    pub session_secret: String,
    pub session_lasts: Duration,
    pub google: Option<Issuer>,
    pub apple: Option<Issuer>,
}

impl SignIn {
    pub fn new(session_secret: String) -> Self {
        SignIn {
            session_secret,
            session_lasts: Duration::from_secs(30 * 24 * 60 * 60),
            google: None,
            apple: None,
        }
    }
}

/// How soon a signer's keys may be fetched again for a key that is not
/// among them.
const KEYS_AGAIN: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(15);

#[derive(Serialize, Deserialize)]
struct Claims {
    /// In a signer's token the person's number there; in a session, the
    /// account.
    sub: String,
    #[serde(default)]
    exp: u64,
}

/// Someone whose tokens sign people in here.
struct Signer {
    /// What the phone calls them: `google`, `apple`.
    name: &'static str,
    /// What they call themselves in their tokens.
    issuers: &'static [&'static str],
    issuer: Issuer,
    keys: tokio::sync::Mutex<Option<(JwkSet, Instant)>>,
}

pub(crate) struct Sessions {
    session_secret: String,
    session_lasts: Duration,
    signers: Vec<Signer>,
    http: reqwest::Client,
}

impl Sessions {
    pub fn new(signin: SignIn, http: reqwest::Client) -> Self {
        let signer = |name, issuers, issuer: Option<Issuer>| {
            issuer.map(|issuer| Signer {
                name,
                issuers,
                issuer,
                keys: tokio::sync::Mutex::default(),
            })
        };
        let google = &["accounts.google.com", "https://accounts.google.com"];
        let signers = [
            signer("google", google, signin.google),
            signer("apple", &["https://appleid.apple.com"], signin.apple),
        ];
        Sessions {
            session_secret: signin.session_secret,
            session_lasts: signin.session_lasts,
            signers: signers.into_iter().flatten().collect(),
            http,
        }
    }

    /// The key of a signer's that signed a token, by the id the token names.
    async fn key(&self, signer: &Signer, id: &str) -> Result<DecodingKey, String> {
        let mut keys = signer.keys.lock().await;
        // Signers change their keys now and then: one that is not known may
        // be new, but is not asked after more than once a minute.
        let ask = match &*keys {
            Some((keys, at)) => keys.find(id).is_none() && at.elapsed() > KEYS_AGAIN,
            None => true,
        };
        if ask {
            let fetched = self
                .http
                .get(&signer.issuer.keys_url)
                .timeout(PATIENCE)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            let fetched = fetched.json().await.map_err(|error| error.to_string())?;
            *keys = Some((fetched, Instant::now()));
        }
        let key = keys.as_ref().and_then(|(keys, _)| keys.find(id));
        let key = key.ok_or("the signer has no such key")?;
        DecodingKey::from_jwk(key).map_err(|error| error.to_string())
    }

    /// The account of whoever a signer signed this token for, in this app.
    async fn account_at(&self, signer: &Signer, token: &str) -> Result<String, String> {
        let unsigned = || format!("{} did not sign this for the app", signer.name);
        let header = decode_header(token).map_err(|_| unsigned())?;
        // Signed with one of the signer's published keys, never with a
        // secret: a token cannot pick a way of signing that needs no key.
        if !matches!(header.alg, Algorithm::RS256 | Algorithm::ES256) {
            return Err(unsigned());
        }
        let key = self.key(signer, &header.kid.unwrap_or_default()).await?;
        let mut expected = Validation::new(header.alg);
        expected.set_audience(&[&signer.issuer.app]);
        expected.set_issuer(signer.issuers);
        let signed = decode::<Claims>(token, &key, &expected).map_err(|_| unsigned())?;
        // Not the person's number itself: that is theirs, and stays here.
        let account = blake3::hash(format!("{}:{}", signer.name, signed.claims.sub).as_bytes());
        Ok(account.to_hex().to_string())
    }

    /// Signs someone in with the token their provider signed for them.
    /// Gives the session their calls then come with.
    pub async fn sign_in(&self, provider: &str, token: &str) -> Result<String, String> {
        let signer = self.signers.iter().find(|signer| signer.name == provider);
        let signer = signer.ok_or_else(|| format!("nobody signs in with {provider} here"))?;
        let account = self.account_at(signer, token).await?;
        let now = UNIX_EPOCH.elapsed().map_err(|error| error.to_string())?;
        let session = Claims {
            sub: account,
            exp: (now + self.session_lasts).as_secs(),
        };
        let secret = EncodingKey::from_secret(self.session_secret.as_bytes());
        let secret = secret.map_err(|error| error.to_string())?;
        encode(&Header::default(), &session, &secret).map_err(|error| error.to_string())
    }

    /// The account a session is for, if this gateway signed it and it has
    /// not run out.
    pub fn account(&self, session: &str) -> Option<String> {
        let secret = DecodingKey::from_secret(self.session_secret.as_bytes()).ok()?;
        let signed = decode::<Claims>(session, &secret, &Validation::new(Algorithm::HS256));
        Some(signed.ok()?.claims.sub)
    }
}

// What a session must outlive is the clock, which tests cannot wait for.
#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    #[test]
    fn a_session_is_believed_until_it_runs_out_and_only_under_its_secret() {
        let sessions = |secret: &str, lasts: u64| {
            let mut signin = SignIn::new(secret.to_string());
            signin.session_lasts = Duration::from_secs(lasts);
            Sessions::new(signin, reqwest::Client::new())
        };
        let session = |sessions: &Sessions, at: SystemTime| {
            let exp = at + sessions.session_lasts;
            let claims = Claims {
                sub: "the-account".to_string(),
                exp: exp.duration_since(UNIX_EPOCH).unwrap().as_secs(),
            };
            let secret = EncodingKey::from_secret(sessions.session_secret.as_bytes()).unwrap();
            encode(&Header::default(), &claims, &secret).unwrap()
        };
        let ours = sessions("the-secret", 3600);

        let fresh = session(&ours, SystemTime::now());
        assert_eq!(ours.account(&fresh), Some("the-account".to_string()));
        assert_eq!(sessions("another-secret", 3600).account(&fresh), None);
        let long_ago = SystemTime::now() - Duration::from_secs(2 * 3600);
        assert_eq!(ours.account(&session(&ours, long_ago)), None);
        assert_eq!(ours.account("not a session"), None);
    }
}

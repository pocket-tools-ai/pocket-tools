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

use crate::error::Error;

/// Someone whose tokens sign people in to the app.
#[derive(Clone, Debug)]
pub struct SignInProvider {
    /// What the phone calls them, and what an account is named after:
    /// under another name everybody would have another account.
    name: &'static str,
    /// Who its tokens say they are from.
    token_issuers: &'static [&'static str],
    /// What the app is called there: the tokens its sign-in gives out are
    /// for one of these and no other.
    app_ids: Vec<String>,
    /// Where they publish the keys they sign with.
    pub keys_url: String,
}

impl SignInProvider {
    /// `client_ids` are the app's client ids at Google: the "web
    /// application" one the phones sign in with, and the "desktop app" one
    /// computers do.
    pub fn google(client_ids: Vec<String>) -> Self {
        SignInProvider {
            name: "google",
            token_issuers: &["accounts.google.com", "https://accounts.google.com"],
            app_ids: client_ids,
            keys_url: "https://www.googleapis.com/oauth2/v3/certs".to_string(),
        }
    }

    /// `bundle_id` is the app's in the App Store.
    pub fn apple(bundle_id: String) -> Self {
        SignInProvider {
            name: "apple",
            token_issuers: &["https://appleid.apple.com"],
            app_ids: vec![bundle_id],
            keys_url: "https://appleid.apple.com/auth/keys".to_string(),
        }
    }
}

/// Who signs people in, and how the gateway's own sessions are signed.
#[derive(Clone, Debug)]
pub struct SignIn {
    /// What sessions are signed with. Another one signs everybody out.
    pub session_secret: String,
    pub providers: Vec<SignInProvider>,
}

impl SignIn {
    pub fn new(session_secret: String) -> Self {
        SignIn {
            session_secret,
            providers: Vec::new(),
        }
    }
}

const SESSION_DURATION: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How soon a signer's keys may be fetched again for a key that is not
/// among them.
const KEYS_REFETCH_INTERVAL: Duration = Duration::from_secs(60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Serialize, Deserialize)]
struct Claims {
    /// In a signer's token the person's number there; in a session, the
    /// account.
    sub: String,
    #[serde(default)]
    exp: u64,
}

struct Signer {
    provider: SignInProvider,
    published_keys: tokio::sync::Mutex<Option<(JwkSet, Instant)>>,
}

pub(crate) struct Sessions {
    signin: SignIn,
    signers: Vec<Signer>,
    http: reqwest::Client,
}

impl Sessions {
    pub fn new(signin: SignIn, http: reqwest::Client) -> Self {
        let signers = signin.providers.iter().map(|provider| Signer {
            provider: provider.clone(),
            published_keys: tokio::sync::Mutex::default(),
        });
        Sessions {
            signers: signers.collect(),
            signin,
            http,
        }
    }

    /// The key of a signer's that signed a token, by the id the token names.
    async fn key(&self, signer: &Signer, id: &str) -> Result<DecodingKey, Error> {
        let mut keys = signer.published_keys.lock().await;
        // Signers change their keys now and then: one that is not known may
        // be new, but is not asked after more than once a minute.
        let ask = match &*keys {
            Some((keys, at)) => keys.find(id).is_none() && at.elapsed() > KEYS_REFETCH_INTERVAL,
            None => true,
        };
        if ask {
            let fetched = self
                .http
                .get(&signer.provider.keys_url)
                .timeout(REQUEST_TIMEOUT)
                .send()
                .await?;
            let fetched = fetched.json().await?;
            *keys = Some((fetched, Instant::now()));
        }
        let key = keys.as_ref().and_then(|(keys, _)| keys.find(id));
        let key = key.ok_or(Error::SignerHasNoSuchKey)?;
        Ok(DecodingKey::from_jwk(key)?)
    }

    /// The account of whoever a signer signed this token for, in this app.
    async fn verify_token(&self, signer: &Signer, token: &str) -> Result<String, Error> {
        let unsigned = || Error::NotSignedForTheApp(signer.provider.name);
        let header = decode_header(token).map_err(|_| unsigned())?;
        // Signed with one of the signer's published keys, never with a
        // secret: a token cannot pick a way of signing that needs no key.
        if !matches!(header.alg, Algorithm::RS256 | Algorithm::ES256) {
            return Err(unsigned());
        }
        let key = self.key(signer, &header.kid.unwrap_or_default()).await?;
        let mut expected = Validation::new(header.alg);
        expected.set_audience(&signer.provider.app_ids);
        expected.set_issuer(signer.provider.token_issuers);
        let signed = decode::<Claims>(token, &key, &expected).map_err(|_| unsigned())?;
        // Not the person's number itself: that is theirs, and stays here.
        let account =
            blake3::hash(format!("{}:{}", signer.provider.name, signed.claims.sub).as_bytes());
        Ok(account.to_hex().to_string())
    }

    /// Signs someone in with the token their provider signed for them.
    /// Gives the session their calls then come with.
    pub async fn sign_in(&self, provider_name: &str, token: &str) -> Result<String, Error> {
        let mut signers = self.signers.iter();
        let signer = signers.find(|signer| signer.provider.name == provider_name);
        let signer =
            signer.ok_or_else(|| Error::UnknownSignInProvider(provider_name.to_string()))?;
        let account = self.verify_token(signer, token).await?;
        let now = UNIX_EPOCH.elapsed()?;
        let session = Claims {
            sub: account,
            exp: (now + SESSION_DURATION).as_secs(),
        };
        let secret = EncodingKey::from_secret(self.signin.session_secret.as_bytes())?;
        Ok(encode(&Header::default(), &session, &secret)?)
    }

    /// The account a session is for, if this gateway signed it and it has
    /// not run out.
    pub fn account(&self, session: &str) -> Option<String> {
        let secret = DecodingKey::from_secret(self.signin.session_secret.as_bytes()).ok()?;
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
        let sessions =
            |secret: &str| Sessions::new(SignIn::new(secret.to_string()), reqwest::Client::new());
        let session = |sessions: &Sessions, at: SystemTime| {
            let exp = at + SESSION_DURATION;
            let claims = Claims {
                sub: "the-account".to_string(),
                exp: exp.duration_since(UNIX_EPOCH).unwrap().as_secs(),
            };
            let secret = sessions.signin.session_secret.as_bytes();
            let secret = EncodingKey::from_secret(secret).unwrap();
            encode(&Header::default(), &claims, &secret).unwrap()
        };
        let ours = sessions("the-secret");

        let fresh = session(&ours, SystemTime::now());
        assert_eq!(ours.account(&fresh), Some("the-account".to_string()));
        assert_eq!(sessions("another-secret").account(&fresh), None);
        let long_ago = SystemTime::now() - 2 * SESSION_DURATION;
        assert_eq!(ours.account(&session(&ours, long_ago)), None);
        assert_eq!(ours.account("not a session"), None);
    }
}

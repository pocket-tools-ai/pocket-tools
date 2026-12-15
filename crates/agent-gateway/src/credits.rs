//! What a call takes from whoever makes it. A plan gives its buyer
//! credits, and RevenueCat keeps them: the gateway asks what an account has
//! left, passes on the purchases phones hand it, and takes what each call
//! cost. Nothing about anybody is kept here.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    ApiError,
    signin::{Sessions, SignIn},
};

/// How long what RevenueCat said an account has left is believed.
const BELIEVED: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(15);
/// Past this many remembered accounts, the ones no longer believed go.
const REMEMBERED: usize = 10_000;
/// The code of the RevenueCat currency a credit is.
const CURRENCY: &str = "CRD";

/// The RevenueCat project the plans' credits are kept in.
#[derive(Clone, Debug)]
pub struct RevenueCat {
    pub api_url: String,
    /// A secret key of the project's, for its v2 API.
    pub secret_key: String,
    pub project: String,
    /// The public keys of the project's App Store and Play Store apps,
    /// which a purchase is handed over with.
    pub apple_key: Option<String>,
    pub google_key: Option<String>,
}

impl RevenueCat {
    pub fn new(secret_key: String, project: String) -> Self {
        RevenueCat {
            api_url: "https://api.revenuecat.com".to_string(),
            secret_key,
            project,
            apple_key: None,
            google_key: None,
        }
    }
}

/// Who pays for the models: whoever signs in and holds a plan, with its
/// credits in this RevenueCat project.
#[derive(Clone)]
pub struct Paying {
    pub signin: SignIn,
    pub revenuecat: RevenueCat,
}

/// A plan as its store sold it to a phone, which RevenueCat checks there.
#[derive(Deserialize)]
pub(crate) struct Purchase {
    /// `ios` or `android`.
    platform: String,
    /// The App Store's signed transaction, or Google Play's purchase token.
    token: String,
    product: Option<String>,
}

/// The plans that pay, and what each has left.
pub(crate) struct Plans {
    pub sessions: Sessions,
    revenuecat: RevenueCat,
    http: reqwest::Client,
    /// What each account had left, and when RevenueCat said so.
    left: Mutex<HashMap<String, (u64, Instant)>>,
    /// The accounts a call of each kind is being made for.
    calling: Mutex<HashSet<(String, &'static str)>>,
}

/// Who pays for one call, for as long as it lasts.
/// What came of taking what a call cost.
pub(crate) enum Charged {
    CreditsLeft,
    UsedUp,
    /// RevenueCat could not be reached, or refused the gateway.
    NotTaken,
}

pub(crate) struct Payer {
    plans: Arc<Plans>,
    account: String,
    kind: &'static str,
}

impl Payer {
    /// Takes what the call cost so far. Says whether the account has
    /// anything left.
    pub async fn charge(&self, credits: u64) -> Charged {
        self.plans.charge(&self.account, credits).await
    }
}

impl Drop for Payer {
    fn drop(&mut self) {
        let mut calling = self
            .plans
            .calling
            .lock()
            .expect("nothing panics while holding it");
        calling.remove(&(self.account.clone(), self.kind));
    }
}

impl Plans {
    pub fn new(paying: Paying, http: reqwest::Client) -> Self {
        Plans {
            sessions: Sessions::new(paying.signin, http.clone()),
            revenuecat: paying.revenuecat,
            http,
            left: Mutex::default(),
            calling: Mutex::default(),
        }
    }

    /// The account a call's session is for.
    fn account(&self, session: Option<&str>) -> Result<String, ApiError> {
        let account = session.and_then(|session| self.sessions.account(session));
        account.ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, "sign in first".to_string()))
    }

    /// Who pays for a call of this `kind` that comes with this session, if
    /// their plan has credits left. One call of a kind at a time: a call is
    /// paid for once it is made, so calls made side by side would all be
    /// let in on the last credit.
    pub async fn admit(
        self: &Arc<Self>,
        session: Option<&str>,
        kind: &'static str,
    ) -> Result<Payer, ApiError> {
        let account = self.account(session)?;
        let calling = (account.clone(), kind);
        if !self
            .calling
            .lock()
            .expect("nothing panics while holding it")
            .insert(calling)
        {
            return Err(ApiError(
                StatusCode::TOO_MANY_REQUESTS,
                "the plan is already paying for one of these".to_string(),
            ));
        }
        let payer = Payer {
            plans: self.clone(),
            account,
            kind,
        };
        let left = self.left(&payer.account).await.map_err(|why| {
            tracing::warn!("RevenueCat did not say what an account has left: {why}");
            ApiError(
                StatusCode::SERVICE_UNAVAILABLE,
                "the plan could not be looked up".to_string(),
            )
        })?;
        if left == 0 {
            return Err(ApiError(
                StatusCode::PAYMENT_REQUIRED,
                "no plan pays for this, or its credits are used up".to_string(),
            ));
        }
        Ok(payer)
    }

    /// Passes on to RevenueCat the plan a phone bought, for the account its
    /// session is for: RevenueCat checks it with the store, follows it
    /// there from then on, and gives the account the plan's credits.
    pub async fn hand_over(&self, session: Option<&str>, plan: Purchase) -> Result<(), ApiError> {
        let account = self.account(session)?;
        let key = match plan.platform.as_str() {
            "ios" => &self.revenuecat.apple_key,
            "android" => &self.revenuecat.google_key,
            _ => &None,
        };
        let refused = |why: &str| ApiError(StatusCode::BAD_REQUEST, why.to_string());
        let key = key
            .as_ref()
            .ok_or_else(|| refused("no plans from that store here"))?;
        let purchase = json!({
            "app_user_id": account,
            "fetch_token": plan.token,
            "product_id": plan.product,
        });
        let answer = self
            .http
            .post(format!("{}/v1/receipts", self.revenuecat.api_url))
            .bearer_auth(key)
            .header("X-Platform", &plan.platform)
            .timeout(PATIENCE)
            .json(&purchase)
            .send()
            .await;
        let taken = match answer {
            Ok(answer) => told(answer).await,
            Err(error) => Err(error.to_string()),
        };
        if let Err(why) = taken {
            tracing::warn!("RevenueCat did not take a purchase: {why}");
            return Err(ApiError(
                StatusCode::BAD_GATEWAY,
                "the purchase was not taken".to_string(),
            ));
        }
        // What the account had before the plan is no longer what it has.
        let mut remembered = self.left.lock().expect("nothing panics while holding it");
        remembered.remove(&account);
        Ok(())
    }

    async fn charge(&self, account: &str, credits: u64) -> Charged {
        if credits == 0 {
            return Charged::CreditsLeft;
        }
        let left = match self.take(account, credits).await {
            Ok(Some(left)) => left,
            // Fewer than that are left: they all go.
            Ok(None) => {
                if let Err(why) = self.take_the_rest(account).await {
                    tracing::warn!("RevenueCat did not take an account's last credits: {why}");
                }
                0
            }
            Err(why) => {
                tracing::warn!("RevenueCat took nothing for a call: {why}");
                // The call is made and went unpaid. Nothing more is served on
                // what was remembered of the account: the next call asks
                // RevenueCat, and is refused for as long as it is down.
                let mut remembered = self.left.lock().expect("nothing panics while holding it");
                remembered.remove(account);
                return Charged::NotTaken;
            }
        };
        self.remember(account, left);
        if left > 0 {
            Charged::CreditsLeft
        } else {
            Charged::UsedUp
        }
    }

    async fn take_the_rest(&self, account: &str) -> Result<(), String> {
        let rest = self.balance(account).await?;
        if rest > 0 {
            self.take(account, rest).await?;
        }
        Ok(())
    }

    fn remember(&self, account: &str, left: u64) {
        let mut remembered = self.left.lock().expect("nothing panics while holding it");
        if remembered.len() >= REMEMBERED {
            remembered.retain(|_, (_, at)| at.elapsed() < BELIEVED);
        }
        remembered.insert(account.to_string(), (left, Instant::now()));
    }

    async fn left(&self, account: &str) -> Result<u64, String> {
        let remembered = self
            .left
            .lock()
            .expect("nothing panics while holding it")
            .get(account)
            .copied();
        if let Some((left, at)) = remembered
            && at.elapsed() < BELIEVED
        {
            return Ok(left);
        }
        let left = self.balance(account).await?;
        self.remember(account, left);
        Ok(left)
    }

    fn currencies(&self, account: &str, path: &str) -> String {
        let RevenueCat {
            api_url, project, ..
        } = &self.revenuecat;
        format!("{api_url}/v2/projects/{project}/customers/{account}/virtual_currencies{path}")
    }

    /// The credits in a list of an account's balances.
    fn credits_in(&self, balances: &Value) -> Option<u64> {
        let balances = balances.get("items")?.as_array()?;
        let credits = balances
            .iter()
            .find(|balance| balance["currency_code"] == CURRENCY)?;
        Some(credits["balance"].as_u64().unwrap_or(0))
    }

    async fn balance(&self, account: &str) -> Result<u64, String> {
        let answer = self
            .http
            .get(self.currencies(account, "?include_empty_balances=true"))
            .bearer_auth(&self.revenuecat.secret_key)
            .timeout(PATIENCE)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        // An account RevenueCat never heard of has nothing.
        if answer.status() == StatusCode::NOT_FOUND {
            return Ok(0);
        }
        let balances = told(answer).await?;
        Ok(self.credits_in(&balances).unwrap_or(0))
    }

    /// Takes credits from an account. `None` if it has fewer than that, and
    /// nothing was taken.
    async fn take(&self, account: &str, credits: u64) -> Result<Option<u64>, String> {
        let taking = json!({ "adjustments": { CURRENCY: -(credits as i64) } });
        let answer = self
            .http
            .post(self.currencies(account, "/transactions"))
            .bearer_auth(&self.revenuecat.secret_key)
            .timeout(PATIENCE)
            .json(&taking)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        if answer.status() == StatusCode::UNPROCESSABLE_ENTITY {
            return Ok(None);
        }
        let balances = told(answer).await?;
        match self.credits_in(&balances) {
            Some(left) => Ok(Some(left)),
            None => self.balance(account).await.map(Some),
        }
    }
}

/// What RevenueCat answered, if it did not refuse.
async fn told(answer: reqwest::Response) -> Result<Value, String> {
    let status = answer.status();
    let body = answer.text().await.map_err(|error| error.to_string())?;
    if !status.is_success() {
        return Err(format!("{status}: {body}"));
    }
    serde_json::from_str(&body).map_err(|error| error.to_string())
}

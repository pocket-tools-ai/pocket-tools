//! RevenueCat keeps the plans' credits. This is all that talks to it.

use std::{str::FromStr, time::Duration};

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::error::Error;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// The code of the RevenueCat currency a credit is.
const CURRENCY: &str = "CRD";
/// The `auto_renewal_status`es of a subscription that goes on past its
/// period; changing product is still a plan.
const RENEWING_STATUSES: [&str; 3] = ["will_renew", "has_already_renewed", "will_change_product"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Store {
    Ios,
    Android,
}

impl Store {
    fn platform(self) -> &'static str {
        match self {
            Store::Ios => "ios",
            Store::Android => "android",
        }
    }
}

impl FromStr for Store {
    type Err = Error;

    fn from_str(platform: &str) -> Result<Self, Error> {
        match platform {
            "ios" => Ok(Store::Ios),
            "android" => Ok(Store::Android),
            _ => Err(Error::NoPlansFromThatStore),
        }
    }
}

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
    http: reqwest::Client,
}

impl RevenueCat {
    pub fn new(secret_key: String, project: String) -> Self {
        RevenueCat {
            api_url: "https://api.revenuecat.com".to_string(),
            secret_key,
            project,
            apple_key: None,
            google_key: None,
            http: reqwest::Client::new(),
        }
    }

    /// Passes on the plan a phone bought in `store`, for RevenueCat to
    /// check there, follow from then on, and give the account its credits.
    pub(crate) async fn register_purchase(
        &self,
        store: Store,
        account: &str,
        token: &str,
        product: Option<&str>,
    ) -> Result<(), Error> {
        let app_key = match store {
            Store::Ios => &self.apple_key,
            Store::Android => &self.google_key,
        };
        let app_key = app_key.as_ref().ok_or(Error::NoPlansFromThatStore)?;
        let purchase = json!({
            "app_user_id": account,
            "fetch_token": token,
            "product_id": product,
        });
        let answer = self
            .http
            .post(format!("{}/v1/receipts", self.api_url))
            .bearer_auth(app_key)
            .header("X-Platform", store.platform())
            .timeout(REQUEST_TIMEOUT)
            .json(&purchase)
            .send()
            .await?;
        read_answer(answer).await?;
        Ok(())
    }

    pub(crate) async fn balance(&self, account: &str) -> Result<u64, Error> {
        let answer = self
            .http
            .get(self.currencies(account, "?include_empty_balances=true"))
            .bearer_auth(&self.secret_key)
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await?;
        // An account RevenueCat never heard of has nothing.
        if answer.status() == StatusCode::NOT_FOUND {
            return Ok(0);
        }
        let balances = read_answer(answer).await?;
        Ok(credits_in(&balances).unwrap_or(0))
    }

    /// Takes credits from an account and says what it has left. `None` if
    /// it had fewer than that, and nothing was taken.
    pub(crate) async fn take_credits_if_enough(
        &self,
        account: &str,
        credits: u64,
    ) -> Result<Option<u64>, Error> {
        let taking = json!({ "adjustments": { CURRENCY: -(credits as i64) } });
        let answer = self
            .http
            .post(self.currencies(account, "/transactions"))
            .bearer_auth(&self.secret_key)
            .timeout(REQUEST_TIMEOUT)
            .json(&taking)
            .send()
            .await?;
        if answer.status() == StatusCode::UNPROCESSABLE_ENTITY {
            return Ok(None);
        }
        let balances = read_answer(answer).await?;
        match credits_in(&balances) {
            Some(left) => Ok(Some(left)),
            None => self.balance(account).await.map(Some),
        }
    }

    /// When the account's plan next renews, in milliseconds since the
    /// epoch: the soonest end of a period among its subscriptions that give
    /// access and go on past it.
    pub(crate) async fn next_renewal_time(&self, account: &str) -> Result<Option<u64>, Error> {
        let answer = self
            .http
            .get(self.customer(account, "/subscriptions"))
            .bearer_auth(&self.secret_key)
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await?;
        if answer.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let subscriptions = read_answer(answer).await?;
        let renewing = |subscription: &&Value| {
            subscription["gives_access"] == true
                && RENEWING_STATUSES
                    .contains(&subscription["auto_renewal_status"].as_str().unwrap_or(""))
        };
        let ends = subscriptions["items"].as_array().into_iter().flatten();
        Ok(ends
            .filter(renewing)
            .filter_map(|subscription| subscription["current_period_ends_at"].as_u64())
            .min())
    }

    fn currencies(&self, account: &str, path: &str) -> String {
        self.customer(account, &format!("/virtual_currencies{path}"))
    }

    fn customer(&self, account: &str, path: &str) -> String {
        let RevenueCat {
            api_url, project, ..
        } = self;
        format!("{api_url}/v2/projects/{project}/customers/{account}{path}")
    }
}

fn credits_in(balances: &Value) -> Option<u64> {
    let balances = balances.get("items")?.as_array()?;
    let credits = balances
        .iter()
        .find(|balance| balance["currency_code"] == CURRENCY)?;
    Some(credits["balance"].as_u64().unwrap_or(0))
}

/// What RevenueCat answered, if it did not refuse.
async fn read_answer(answer: reqwest::Response) -> Result<Value, Error> {
    let status = answer.status();
    let body = answer.text().await?;
    if !status.is_success() {
        return Err(Error::RevenueCatRefused { status, body });
    }
    Ok(serde_json::from_str(&body)?)
}

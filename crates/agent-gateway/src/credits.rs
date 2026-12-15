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

use crate::{
    ApiError,
    error::Error,
    revenuecat::RevenueCat,
    signin::{Sessions, SignIn},
};

/// How long what RevenueCat said an account has left is believed.
const BELIEVED: Duration = Duration::from_secs(60);
/// Past this many remembered accounts, the ones no longer believed go.
const REMEMBERED: usize = 10_000;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Call {
    Coding,
    Voice,
}

pub(crate) struct Plans {
    pub sessions: Sessions,
    revenuecat: RevenueCat,
    /// What each account had left, and when RevenueCat said so.
    left: Mutex<HashMap<String, (u64, Instant)>>,
    being_made: Mutex<HashSet<(String, Call)>>,
}

pub(crate) enum Charged {
    CreditsLeft,
    UsedUp,
    /// RevenueCat could not be reached, or refused the gateway.
    NotTaken,
}

/// Who pays for one call, for as long as it lasts.
pub(crate) struct Payer {
    plans: Arc<Plans>,
    account: String,
    call: Call,
}

impl Payer {
    /// Takes what the call cost so far.
    pub async fn charge(&self, credits: u64) -> Charged {
        self.plans.charge(&self.account, credits).await
    }
}

impl Drop for Payer {
    fn drop(&mut self) {
        let mut being_made = self
            .plans
            .being_made
            .lock()
            .expect("nothing panics while holding it");
        being_made.remove(&(self.account.clone(), self.call));
    }
}

impl Plans {
    pub fn new(paying: Paying, http: reqwest::Client) -> Self {
        Plans {
            sessions: Sessions::new(paying.signin, http),
            revenuecat: paying.revenuecat,
            left: Mutex::default(),
            being_made: Mutex::default(),
        }
    }

    fn account(&self, session: Option<&str>) -> Result<String, ApiError> {
        let account = session.and_then(|session| self.sessions.account(session));
        account.ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, "sign in first".to_string()))
    }

    /// Who pays for a call that comes with this session, if their plan has
    /// credits left. One call of a kind at a time: a call is paid for once
    /// it is made, so calls made side by side would all be let in on the
    /// last credit.
    pub async fn admit(
        self: &Arc<Self>,
        session: Option<&str>,
        call: Call,
    ) -> Result<Payer, ApiError> {
        let account = self.account(session)?;
        if !self
            .being_made
            .lock()
            .expect("nothing panics while holding it")
            .insert((account.clone(), call))
        {
            return Err(ApiError(
                StatusCode::TOO_MANY_REQUESTS,
                "the plan is already paying for one of these".to_string(),
            ));
        }
        let payer = Payer {
            plans: self.clone(),
            account,
            call,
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
    /// session is for.
    pub async fn hand_over(&self, session: Option<&str>, plan: Purchase) -> Result<(), ApiError> {
        let account = self.account(session)?;
        let handed_over = async {
            let store = plan.platform.parse()?;
            let product = plan.product.as_deref();
            self.revenuecat
                .hand_over(store, &account, &plan.token, product)
                .await
        };
        match handed_over.await {
            Ok(()) => {}
            Err(why @ Error::NoPlansFromThatStore) => {
                return Err(ApiError(StatusCode::BAD_REQUEST, why.to_string()));
            }
            Err(why) => {
                tracing::warn!("RevenueCat did not take a purchase: {why}");
                return Err(ApiError(
                    StatusCode::BAD_GATEWAY,
                    "the purchase was not taken".to_string(),
                ));
            }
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
        let left = match self.revenuecat.take(account, credits).await {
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

    async fn take_the_rest(&self, account: &str) -> Result<(), Error> {
        let rest = self.revenuecat.balance(account).await?;
        if rest > 0 {
            self.revenuecat.take(account, rest).await?;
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

    async fn left(&self, account: &str) -> Result<u64, Error> {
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
        let left = self.revenuecat.balance(account).await?;
        self.remember(account, left);
        Ok(left)
    }
}

//! What a call takes from whoever makes it. A plan gives its buyer
//! credits, and RevenueCat keeps them: the gateway asks what an account has
//! left, passes on the purchases phones hand it, and takes what each call
//! cost. Nothing about anybody is kept here but what calls under way have
//! reserved, what a charge that failed left owed, and for a minute what
//! RevenueCat last said an account has left, so that a talk's charges and a
//! change's calls do not each ask it again.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::{
    error::Error,
    refusal::Refusal,
    revenuecat::RevenueCat,
    signin::{Sessions, SignIn},
};

/// How long what RevenueCat said an account has left is believed.
const BALANCE_CACHE_DURATION: Duration = Duration::from_secs(60);
/// Past this many cached accounts, the ones no longer believed go.
const MAX_CACHED_BALANCES: usize = 10_000;
/// RevenueCat not answering once is no reason for a call to go unpaid.
const CHARGE_ATTEMPTS: u32 = 3;
/// Doubled after each attempt.
const FIRST_CHARGE_RETRY_DELAY: Duration = Duration::from_millis(250);

/// Who pays for the models: whoever signs in and holds a plan, with its
/// credits in this RevenueCat project.
#[derive(Clone)]
pub struct PaymentConfig {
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

pub(crate) struct AccountCredits {
    pub sessions: Sessions,
    revenuecat: RevenueCat,
    /// What each account had left, and when RevenueCat said so.
    cached_balances: Mutex<HashMap<String, (u64, Instant)>>,
    // A call is paid for once it is made, so each call under way holds back
    // the most it may cost, and calls side by side are let in only while
    // what is left covers them all. Like what is owed, this lives in the
    // gateway's memory: it is one process, and a restart ends the calls
    // under way with it.
    reserved: Mutex<HashMap<String, u64>>,
    // Charges RevenueCat did not take, owed until it does. In memory: the
    // gateway is one process, and a restart forgets only what went unpaid
    // while RevenueCat was down.
    owed: Mutex<HashMap<String, u64>>,
}

/// `renews` is in milliseconds since the epoch, and missing without a plan
/// that renews.
#[derive(Serialize, Debug)]
pub(crate) struct Credits {
    left: u64,
    renews: Option<u64>,
}

pub(crate) enum Charged {
    CreditsLeft,
    UsedUp,
    /// RevenueCat could not be reached, or refused the gateway: it is owed.
    NotTaken,
}

/// Who pays for one call, for as long as it lasts; what it reserved is
/// released when it ends, however it ends.
pub(crate) struct Payer {
    plans: Arc<AccountCredits>,
    account: String,
    reserved: u64,
}

impl Payer {
    pub fn reserved(&self) -> u64 {
        self.reserved
    }

    // Used up only once nothing at all is left: what other calls under way
    // reserved is the most they may cost, not what they took, and a talk
    // cut off for it would end on credits still there.
    pub async fn charge(&self, credits: u64) -> Charged {
        self.plans.charge(&self.account, credits).await
    }
}

impl Drop for Payer {
    fn drop(&mut self) {
        let mut reserved = lock(&self.plans.reserved);
        if let Some(all) = reserved.get_mut(&self.account) {
            *all = all.saturating_sub(self.reserved);
            if *all == 0 {
                reserved.remove(&self.account);
            }
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().expect("nothing panics while holding it")
}

impl AccountCredits {
    pub fn new(payment: PaymentConfig, http: reqwest::Client) -> Self {
        AccountCredits {
            sessions: Sessions::new(payment.signin, http),
            revenuecat: payment.revenuecat,
            cached_balances: Mutex::default(),
            reserved: Mutex::default(),
            owed: Mutex::default(),
        }
    }

    fn account(&self, session: Option<&str>) -> Result<String, Refusal> {
        let account = session.and_then(|session| self.sessions.account(session));
        account.ok_or(Refusal::SignedOut)
    }

    /// Who pays for a call that comes with this session, if their plan has
    /// credits left. `reserving` is told how many of those their calls
    /// under way have not reserved, and says how many this call reserves,
    /// and what else it decided with them, or refuses it.
    pub async fn authorize_call_and_reserve_credits<T>(
        self: &Arc<Self>,
        session: Option<&str>,
        reserving: impl FnOnce(u64) -> Result<(u64, T), Refusal>,
    ) -> Result<(Payer, T), Refusal> {
        let account = self.account(session)?;
        self.pay_what_is_owed(&account).await?;
        let left = self.balance(&account).await.map_err(|why| {
            tracing::warn!("RevenueCat did not say what an account has left: {why}");
            Refusal::PlanNotLookedUp
        })?;
        // Looked at and added to at once: otherwise calls side by side would
        // each miss what the others are about to reserve.
        let mut reserved = lock(&self.reserved);
        if left == 0 {
            return Err(Refusal::Unpaid);
        }
        let all = reserved.get(&account).copied().unwrap_or(0);
        let (reserves, decided) = reserving(left.saturating_sub(all))?;
        if reserves > 0 {
            reserved.insert(account.clone(), all + reserves);
        }
        let payer = Payer {
            plans: self.clone(),
            account,
            reserved: reserves,
        };
        Ok((payer, decided))
    }

    /// What the plan of whoever this session is for has left, as RevenueCat
    /// says it now, less what is owed, and when it renews.
    pub async fn credits(&self, session: Option<&str>) -> Result<Credits, Refusal> {
        let account = self.account(session)?;
        let looked_up = async {
            let left = self.revenuecat.balance(&account).await?;
            self.cache_balance(&account, left);
            let renews = self.revenuecat.next_renewal_time(&account).await?;
            Ok::<_, Error>((left, renews))
        };
        let (left, renews) = looked_up.await.map_err(|why| {
            tracing::warn!("RevenueCat did not say what an account has: {why}");
            Refusal::PlanNotLookedUp
        })?;
        let owed = lock(&self.owed).get(&account).copied().unwrap_or(0);
        Ok(Credits {
            left: left.saturating_sub(owed),
            renews,
        })
    }

    async fn pay_what_is_owed(&self, account: &str) -> Result<(), Refusal> {
        let owed = lock(&self.owed).remove(account);
        let Some(owed) = owed else {
            return Ok(());
        };
        match self.charge(account, owed).await {
            // Owed again, until RevenueCat takes it.
            Charged::NotTaken => Err(Refusal::EarlierCallUnpaid),
            Charged::CreditsLeft | Charged::UsedUp => Ok(()),
        }
    }

    /// Passes on to RevenueCat the plan a phone bought, for the account its
    /// session is for.
    pub async fn register_purchase(
        &self,
        session: Option<&str>,
        plan: Purchase,
    ) -> Result<(), Refusal> {
        let account = self.account(session)?;
        let registered = async {
            let store = plan.platform.parse()?;
            let product = plan.product.as_deref();
            self.revenuecat
                .register_purchase(store, &account, &plan.token, product)
                .await
        };
        match registered.await {
            Ok(()) => {}
            Err(Error::NoPlansFromThatStore) => return Err(Refusal::NoPlansFromThatStore),
            Err(why) => {
                tracing::warn!("RevenueCat did not take a purchase: {why}");
                return Err(Refusal::PurchaseNotTaken);
            }
        }
        // What the account had before the plan is no longer what it has.
        lock(&self.cached_balances).remove(&account);
        Ok(())
    }

    async fn charge(&self, account: &str, credits: u64) -> Charged {
        if credits == 0 {
            return Charged::CreditsLeft;
        }
        let mut wait = FIRST_CHARGE_RETRY_DELAY;
        let mut attempt = 1;
        // An attempt whose answer was lost on the way back may have taken
        // the credits already, and the next takes them again: charging
        // twice now and then costs less than never charging.
        let left = loop {
            match self.take_credits_or_all_left(account, credits).await {
                Ok(left) => break left,
                Err(why) if attempt < CHARGE_ATTEMPTS => {
                    tracing::info!("RevenueCat took nothing for a call, trying again: {why}");
                    tokio::time::sleep(wait).await;
                    wait *= 2;
                    attempt += 1;
                }
                Err(why) => {
                    tracing::warn!("RevenueCat took nothing for a call, now owed: {why}");
                    *lock(&self.owed).entry(account.to_string()).or_default() += credits;
                    // Nothing more is served on what was remembered of the
                    // account: the next call asks RevenueCat, and pays what
                    // is owed first.
                    lock(&self.cached_balances).remove(account);
                    return Charged::NotTaken;
                }
            }
        };
        self.cache_balance(account, left);
        if left > 0 {
            Charged::CreditsLeft
        } else {
            Charged::UsedUp
        }
    }

    /// Takes `credits`, or all that is left if fewer are. Says what is left.
    async fn take_credits_or_all_left(&self, account: &str, credits: u64) -> Result<u64, Error> {
        if let Some(left) = self
            .revenuecat
            .take_credits_if_enough(account, credits)
            .await?
        {
            return Ok(left);
        }
        let rest = self.revenuecat.balance(account).await?;
        if rest > 0 {
            self.revenuecat
                .take_credits_if_enough(account, rest)
                .await?;
        }
        Ok(0)
    }

    fn cache_balance(&self, account: &str, left: u64) {
        let mut cached = lock(&self.cached_balances);
        if cached.len() >= MAX_CACHED_BALANCES {
            cached.retain(|_, (_, at)| at.elapsed() < BALANCE_CACHE_DURATION);
        }
        cached.insert(account.to_string(), (left, Instant::now()));
    }

    async fn balance(&self, account: &str) -> Result<u64, Error> {
        let cached = lock(&self.cached_balances).get(account).copied();
        if let Some((left, at)) = cached
            && at.elapsed() < BALANCE_CACHE_DURATION
        {
            return Ok(left);
        }
        let left = self.revenuecat.balance(account).await?;
        self.cache_balance(account, left);
        Ok(left)
    }
}

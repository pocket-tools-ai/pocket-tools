//! When to try again what failed for a blob: fetching it, or handing it to
//! the relay.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use iroh_blobs::Hash;

const FIRST_RETRY: Duration = Duration::from_secs(2);
const LAST_RETRY: Duration = Duration::from_secs(30);

struct Retry {
    /// Never, for a blob larger than any may be.
    at: Option<Instant>,
    wait: Duration,
}

#[derive(Default)]
pub(super) struct Retries(HashMap<Hash, Retry>);

impl Retries {
    pub(super) fn keep_only(&mut self, is_needed: impl Fn(&Hash) -> bool) {
        self.0.retain(|hash, _| is_needed(hash));
    }

    pub(super) fn is_waiting(&self, hash: &Hash, now: Instant) -> bool {
        let retry = self.0.get(hash);
        retry.is_some_and(|retry| retry.at.is_none_or(|at| at > now))
    }

    pub(super) fn forget_after_success(&mut self, hash: &Hash) {
        self.0.remove(hash);
    }

    /// Waits longer each time, up to half a minute.
    pub(super) fn schedule_next_try(&mut self, hash: Hash, why: &str) {
        let wait = self.0.get(&hash).map_or(FIRST_RETRY, |retry| retry.wait);
        if wait < LAST_RETRY && wait * 2 >= LAST_RETRY {
            log::warn!("Blob {hash} is still not where it should be: {why}");
        }
        let retry = Retry {
            at: Some(Instant::now() + wait),
            wait: (wait * 2).min(LAST_RETRY),
        };
        self.0.insert(hash, retry);
    }

    pub(super) fn never_try_again(&mut self, hash: Hash) {
        let never = Retry {
            at: None,
            wait: LAST_RETRY,
        };
        self.0.insert(hash, never);
    }

    pub(super) fn next_try_at(&self) -> Option<Instant> {
        self.0.values().filter_map(|retry| retry.at).min()
    }
}

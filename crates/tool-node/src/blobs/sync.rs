//! A tool's blobs on the move. One loop makes what this device holds match
//! what the tool needs here (`needed.rs`): it keeps what is needed and lets
//! go of the rest, fetches what is missing, from the relay first
//! (`relay.rs`) and then from others in the tool's network
//! (`from_peers.rs`), and hands the relay what it lacks. Nobody tells it
//! anything: it looks again whenever the tool's stores take an operation in,
//! and now and then.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures::StreamExt;
use iroh::EndpointId;
use iroh_blobs::{Hash, api::downloader::Downloader};
use tokio::sync::broadcast::{self, error::RecvError};
use tool::{Author, BlobHash, BundleHash};
use tool_store::{StoreEvent, ToolStore};

use super::{
    blob_hash,
    from_peers::{downloader_in, fetch_capped, who_may_have},
    needed::needed,
    relay::{Missed, download_blob, upload_blob},
    retries::Retries,
};
use crate::{Blobs, ToolNodeError, relay::BlobRelay};

/// How long the loop rests when no operation arrives: what changed without
/// one, like someone who has a missing blob coming online, is seen then.
const LOOK_AGAIN_EVERY: Duration = Duration::from_secs(60);
const FETCHED_AT_ONCE: usize = 4;

/// What the node's serving and its loop share. Cheap to clone.
#[derive(Clone)]
pub(super) struct BlobSync {
    pub(super) blobs: Blobs,
    pub(super) store: ToolStore,
    pub(super) me: Author,
    relay: Option<Arc<dyn BlobRelay>>,
    downloader: Downloader,
    arrived: broadcast::Sender<BlobHash>,
    /// The blobs the relay is known to hold, for as long as the node runs:
    /// it is not asked about them again.
    on_relay: Arc<Mutex<HashSet<Hash>>>,
}

/// Resolves once the store takes an operation in, valid yet or not: its
/// blobs are fetched before it is. Never if the store is gone.
async fn an_operation_taken_in(events: &mut broadcast::Receiver<StoreEvent>) {
    loop {
        match events.recv().await {
            // Some went unheard: one of them was an operation taken in.
            Ok(StoreEvent::OperationTakenIn) | Err(RecvError::Lagged(_)) => return,
            Ok(_) => {}
            Err(RecvError::Closed) => std::future::pending().await,
        }
    }
}

impl BlobSync {
    pub(super) fn new(
        blobs: Blobs,
        store: &ToolStore,
        me: Author,
        relay: Option<Arc<dyn BlobRelay>>,
        iroh: &iroh::Endpoint,
    ) -> Self {
        let downloader = downloader_in(store.tool().network_id(), &blobs, iroh);
        BlobSync {
            blobs,
            store: store.clone(),
            me,
            relay,
            downloader,
            arrived: broadcast::channel(256).0,
            on_relay: Arc::default(),
        }
    }

    /// Each blob that arrives on this device from someone else.
    pub(super) fn arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.arrived.subscribe()
    }

    fn on_relay(&self) -> std::sync::MutexGuard<'_, HashSet<Hash>> {
        self.on_relay
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) async fn run(self) {
        let mut events = self.store.events();
        let mut retries = Retries::default();
        loop {
            // Everything so far counts as seen before looking, so what is
            // taken in meanwhile is not missed.
            events = events.resubscribe();
            match self.reconcile(&mut retries).await {
                // What arrived may be a bundle's list, whose files are
                // needed from now on.
                Ok(true) => continue,
                Ok(false) => {}
                Err(error) => log::warn!("Could not sync the tool's blobs: {error}"),
            }
            let now = Instant::now();
            let rest = retries.next().map_or(LOOK_AGAIN_EVERY, |at| {
                at.saturating_duration_since(now).min(LOOK_AGAIN_EVERY)
            });
            let _ = tokio::time::timeout(rest, an_operation_taken_in(&mut events)).await;
        }
    }

    /// One pass of making this device match what the tool needs. Says
    /// whether any blob arrived.
    async fn reconcile(&self, retries: &mut Retries) -> Result<bool, ToolNodeError> {
        let needed = needed(&self.store, &self.blobs, &self.me).await?;
        let network = self.store.tool().network_id();
        // Kept before they are fetched, so what half arrived is kept too.
        self.blobs
            .keep_only(network, needed.keys().copied().collect())
            .await
            .map_err(|error| ToolNodeError::Blobs(error.to_string()))?;
        retries.keep_only(|hash| needed.contains_key(hash));

        let now = Instant::now();
        let (mut here, mut missing) = (Vec::new(), Vec::new());
        for (hash, named_in) in &needed {
            if retries.is_waiting(hash, now) {
                continue;
            }
            if self.blobs.has(*hash).await {
                here.push(*hash);
            } else {
                missing.push((*hash, who_may_have(&self.store, &self.me, named_in)));
            }
        }
        self.hand_to_relay(here, retries).await;
        Ok(self.fetch(missing, retries).await)
    }

    async fn hand_to_relay(&self, here: Vec<Hash>, retries: &mut Retries) {
        let Some(relay) = &self.relay else {
            return;
        };
        for hash in here {
            if self.on_relay().contains(&hash) {
                continue;
            }
            match upload_blob(&self.blobs, relay.as_ref(), hash).await {
                Ok(()) => {
                    self.on_relay().insert(hash);
                    retries.worked(&hash);
                }
                Err(error) => retries.later(hash, &error.to_string()),
            }
        }
    }

    /// Says whether any blob arrived.
    async fn fetch(&self, missing: Vec<(Hash, Vec<EndpointId>)>, retries: &mut Retries) -> bool {
        let fetching = futures::stream::iter(missing)
            .map(|(hash, peers)| async move { (hash, self.fetch_one(hash, peers).await) })
            .buffer_unordered(FETCHED_AT_ONCE);
        let fetched: Vec<_> = fetching.collect().await;
        let mut any_arrived = false;
        for (hash, fetched) in fetched {
            match fetched {
                Ok(()) => {
                    any_arrived = true;
                    retries.worked(&hash);
                    // Nobody may be listening.
                    let _ = self.arrived.send(blob_hash(hash));
                }
                Err(Missed::TooLarge(size)) => {
                    log::warn!("Refused blob {hash}: it weighs {size} bytes");
                    retries.never(hash);
                }
                Err(Missed::Failed(reason)) => retries.later(hash, &reason),
            }
        }
        any_arrived
    }

    /// From the relay first, then from the first of `peers` that serves it.
    async fn fetch_one(&self, hash: Hash, peers: Vec<EndpointId>) -> Result<(), Missed> {
        let mut missed = Missed::Failed("nobody who has it could be reached".to_string());
        if let Some(relay) = &self.relay {
            match download_blob(&self.blobs, relay.as_ref(), hash).await {
                Ok(()) => {
                    self.on_relay().insert(hash);
                    return Ok(());
                }
                Err(Missed::TooLarge(size)) => return Err(Missed::TooLarge(size)),
                Err(failed) => missed = failed,
            }
        }
        if peers.is_empty() {
            return Err(missed);
        }
        fetch_capped(&self.downloader, &self.blobs, hash, peers).await
    }

    /// Hands every blob of the bundle to the relay, whether the tool's
    /// versions name it or not. Refused without a relay.
    pub(super) async fn upload_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        let relay = self.relay.as_ref().ok_or(ToolNodeError::NoRelay)?;
        for hash in self.blobs.bundle_blobs(bundle).await {
            if self.on_relay().contains(&hash) {
                continue;
            }
            upload_blob(&self.blobs, relay.as_ref(), hash)
                .await
                .map_err(|error| ToolNodeError::Relay(error.to_string()))?;
            self.on_relay().insert(hash);
        }
        Ok(())
    }

    /// Whether the relay holds every blob the tool needs that this device
    /// has. True without a relay: there is nobody to send to.
    pub(super) async fn has_nothing_left_to_send(&self) -> bool {
        if self.relay.is_none() {
            return true;
        }
        let Ok(needed) = needed(&self.store, &self.blobs, &self.me).await else {
            return false;
        };
        for hash in needed.keys() {
            if !self.on_relay().contains(hash) && self.blobs.has(*hash).await {
                return false;
            }
        }
        true
    }
}

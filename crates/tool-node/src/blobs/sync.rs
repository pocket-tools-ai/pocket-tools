//! One loop makes what this device holds match what the tool needs here. Nobody
//! tells it anything: it looks again whenever an operation is ingested, and now
//! and then.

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
use tool_relay::BlobRelay;
use tool_store::{StoreEvent, ToolStore};

use super::{
    blob_hash,
    from_peers::{
        PeerFetchError, downloader_in, fetch_blob_from_peers, list_peers_that_may_have_blob,
    },
    needed::list_needed_blobs,
    relay::{download_blob, upload_blob},
    retries::Retries,
};
use crate::{Blobs, ToolNodeError};

/// What changes without an operation, like someone who has a missing blob coming
/// online, is seen then.
const LOOK_AGAIN_EVERY: Duration = Duration::from_secs(60);
const FETCHED_AT_ONCE: usize = 4;

#[derive(Clone)]
pub(super) struct BlobSync {
    pub(super) blobs: Blobs,
    pub(super) store: ToolStore,
    pub(super) me: Author,
    relay: Option<Arc<dyn BlobRelay>>,
    downloader: Downloader,
    arrived: broadcast::Sender<BlobHash>,
    /// What the relay is known to hold, so it is not asked again.
    on_relay: Arc<Mutex<HashSet<Hash>>>,
}

/// Valid yet or not: its blobs are fetched before it is.
async fn until_operation_ingested(events: &mut broadcast::Receiver<StoreEvent>) {
    loop {
        match events.recv().await {
            Ok(StoreEvent::OperationIngested) | Err(RecvError::Lagged(_)) => return,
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
            // Before looking, so what is ingested meanwhile is not missed.
            events = events.resubscribe();
            match self.sync_blobs_once(&mut retries).await {
                // What arrived may be a bundle's list, whose files are needed now.
                Ok(true) => continue,
                Ok(false) => {}
                Err(error) => log::warn!("Could not sync the tool's blobs: {error}"),
            }
            let now = Instant::now();
            let rest = retries.next_try_at().map_or(LOOK_AGAIN_EVERY, |at| {
                at.saturating_duration_since(now).min(LOOK_AGAIN_EVERY)
            });
            let _ = tokio::time::timeout(rest, until_operation_ingested(&mut events)).await;
        }
    }

    /// Says whether any blob arrived.
    async fn sync_blobs_once(&self, retries: &mut Retries) -> Result<bool, ToolNodeError> {
        let needed = list_needed_blobs(&self.store, &self.blobs, &self.me).await?;
        let network_id = self.store.tool().network_id();
        // Kept before they are fetched, so what half arrived is kept too.
        self.blobs
            .keep_only_needed_blobs(network_id, needed.keys().copied().collect())
            .await
            .map_err(ToolNodeError::blobs)?;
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
                missing.push((
                    *hash,
                    list_peers_that_may_have_blob(&self.store, &self.me, named_in),
                ));
            }
        }
        self.upload_missing_to_relay(here, retries).await;
        Ok(self.fetch(missing, retries).await)
    }

    async fn upload_missing_to_relay(&self, here: Vec<Hash>, retries: &mut Retries) {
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
                    retries.forget_after_success(&hash);
                }
                Err(error) => retries.schedule_next_try(hash, &error.to_string()),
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
                    retries.forget_after_success(&hash);
                    let _ = self.arrived.send(blob_hash(hash));
                }
                Err(PeerFetchError::TooLarge(size)) => {
                    log::warn!("Refused blob {hash}: it weighs {size} bytes");
                    retries.never_try_again(hash);
                }
                Err(PeerFetchError::Failed(reason)) => retries.schedule_next_try(hash, &reason),
            }
        }
        any_arrived
    }

    async fn fetch_one(&self, hash: Hash, peers: Vec<EndpointId>) -> Result<(), PeerFetchError> {
        let mut missed = PeerFetchError::Failed("nobody who has it could be reached".to_string());
        if let Some(relay) = &self.relay {
            match download_blob(&self.blobs, relay.as_ref(), hash).await {
                Ok(()) => {
                    self.on_relay().insert(hash);
                    return Ok(());
                }
                Err(failed) => missed = PeerFetchError::Failed(failed),
            }
        }
        if peers.is_empty() {
            return Err(missed);
        }
        fetch_blob_from_peers(&self.downloader, &self.blobs, hash, peers).await
    }

    pub(super) async fn upload_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        let relay = self.relay.as_ref().ok_or(ToolNodeError::NoRelay)?;
        for hash in self.blobs.bundle_blobs(bundle).await {
            if self.on_relay().contains(&hash) {
                continue;
            }
            upload_blob(&self.blobs, relay.as_ref(), hash)
                .await
                .map_err(ToolNodeError::relay)?;
            self.on_relay().insert(hash);
        }
        Ok(())
    }

    pub(super) async fn has_nothing_left_to_send(&self) -> bool {
        if self.relay.is_none() {
            return true;
        }
        let Ok(needed) = list_needed_blobs(&self.store, &self.blobs, &self.me).await else {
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

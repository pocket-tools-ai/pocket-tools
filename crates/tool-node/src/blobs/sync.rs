//! A tool's blobs on the move. One loop makes what this device holds match
//! what the tool needs here (`needed.rs`): it keeps what is needed and lets
//! go of the rest, fetches what is missing, from the relay first and then
//! from others in the tool's network, and hands the relay what it lacks.
//! Nobody tells it anything: it looks again whenever the tool's stores take
//! an operation in, and now and then.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use futures::StreamExt;
use iroh::{EndpointAddr, EndpointId};
use iroh_blobs::{
    BlobsProtocol, Hash,
    api::{TempTag, downloader::Downloader},
    protocol::{ChunkRanges, ChunkRangesExt, ChunkRangesSeq, GetRequest},
    provider::events::{ConnectMode, EventMask, EventSender, ObserveMode, RequestMode},
    util::connection_pool,
};
use tokio::{sync::broadcast, task::AbortHandle};
use tool::{BlobHash, BundleHash, NetworkId};

use super::{
    MAX_BLOB_BYTES, blob_hash,
    needed::{NamedIn, needed},
};
use crate::{
    Blobs, Envelope, ToolNodeError, ToolStore,
    relay::{BlobRelay, Missed, download_blob, upload_blob},
    spaces::OpenSpaces,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const SIZE_TIMEOUT: Duration = Duration::from_secs(15);
const FETCH_TIMEOUT: Duration = Duration::from_secs(60);
const FIRST_RETRY: Duration = Duration::from_secs(2);
const LAST_RETRY: Duration = Duration::from_secs(30);
/// How long the loop rests when no operation arrives: what changed without
/// one, like someone who has a missing blob coming online, is seen then.
const LOOK_AGAIN_EVERY: Duration = Duration::from_secs(60);
const FETCHED_AT_ONCE: usize = 4;

/// When to try again what failed for a blob: fetching it, or handing it to
/// the relay.
struct Retry {
    /// Never, for a blob larger than any may be.
    at: Option<Instant>,
    wait: Duration,
}

impl Retry {
    fn never() -> Self {
        Retry {
            at: None,
            wait: LAST_RETRY,
        }
    }

    fn is_due(&self, now: Instant) -> bool {
        self.at.is_some_and(|at| at <= now)
    }
}

/// Waits longer each time, up to half a minute.
fn retry_later(retries: &mut HashMap<Hash, Retry>, hash: Hash, why: &str) {
    let wait = retries.get(&hash).map_or(FIRST_RETRY, |retry| retry.wait);
    if wait < LAST_RETRY && wait * 2 >= LAST_RETRY {
        log::warn!("Blob {hash} is still not where it should be: {why}");
    }
    let retry = Retry {
        at: Some(Instant::now() + wait),
        wait: (wait * 2).min(LAST_RETRY),
    };
    retries.insert(hash, retry);
}

/// As p2panda names every protocol of a network, so the downloader reaches
/// the same protocol the tool's nodes serve their blobs on.
fn blobs_alpn_in(network: NetworkId) -> Vec<u8> {
    p2panda_core::Hash::digest([iroh_blobs::ALPN, network.as_bytes().as_slice()].concat())
        .as_bytes()
        .to_vec()
}

/// What the node's serving and its loop share. Cheap to clone.
#[derive(Clone)]
pub(super) struct BlobSync {
    pub(super) blobs: Blobs,
    pub(super) store: ToolStore,
    pub(super) me: String,
    relay: Option<Arc<dyn BlobRelay>>,
    /// Dials only within the tool's network.
    downloader: Downloader,
    arrived: broadcast::Sender<BlobHash>,
    /// The blobs the relay is known to hold, for as long as the node runs:
    /// it is not asked about them again.
    on_relay: Arc<Mutex<HashSet<Hash>>>,
}

impl BlobSync {
    fn on_relay(&self) -> std::sync::MutexGuard<'_, HashSet<Hash>> {
        self.on_relay
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    async fn run(self) {
        let mut taken_in = self.store.taken_in();
        let mut retries = HashMap::new();
        loop {
            // Seen before looking, so what is taken in meanwhile is not
            // missed.
            taken_in.borrow_and_update();
            match self.reconcile(&mut retries).await {
                // What arrived may be a bundle's list, whose files are
                // needed from now on.
                Ok(true) => continue,
                Ok(false) => {}
                Err(error) => log::warn!("Could not sync the tool's blobs: {error}"),
            }
            let now = Instant::now();
            let next_retry = retries.values().filter_map(|retry| retry.at).min();
            let rest = next_retry.map_or(LOOK_AGAIN_EVERY, |at| {
                at.saturating_duration_since(now).min(LOOK_AGAIN_EVERY)
            });
            let _ = tokio::time::timeout(rest, taken_in.changed()).await;
        }
    }

    /// One pass of making this device match what the tool needs. Says
    /// whether any blob arrived.
    async fn reconcile(&self, retries: &mut HashMap<Hash, Retry>) -> Result<bool, ToolNodeError> {
        let needed = needed(&self.store, &self.blobs, &self.me).await?;
        let network = self.store.tool().network_id();
        // Kept before they are fetched, so what half arrived is kept too.
        self.blobs
            .keep_only(network, needed.keys().copied().collect())
            .await
            .map_err(|error| ToolNodeError::Blobs(error.to_string()))?;
        retries.retain(|hash, _| needed.contains_key(hash));

        let now = Instant::now();
        let (mut here, mut missing) = (Vec::new(), Vec::new());
        for (hash, named_in) in &needed {
            if retries.get(hash).is_some_and(|retry| !retry.is_due(now)) {
                continue;
            }
            if self.blobs.has(*hash).await {
                here.push(*hash);
            } else {
                missing.push((*hash, self.peers(named_in)));
            }
        }

        if let Some(relay) = &self.relay {
            for hash in here {
                if self.on_relay().contains(&hash) {
                    continue;
                }
                match upload_blob(&self.blobs, relay.as_ref(), hash).await {
                    Ok(()) => {
                        self.on_relay().insert(hash);
                        retries.remove(&hash);
                    }
                    Err(error) => retry_later(retries, hash, &error.to_string()),
                }
            }
        }

        let fetching = futures::stream::iter(missing)
            .map(|(hash, peers)| {
                let this = self.clone();
                async move { (hash, this.fetch(hash, peers).await) }
            })
            .buffer_unordered(FETCHED_AT_ONCE);
        let fetched: Vec<_> = fetching.collect().await;
        let mut any_arrived = false;
        for (hash, fetched) in fetched {
            match fetched {
                Ok(()) => {
                    any_arrived = true;
                    retries.remove(&hash);
                    // Nobody may be listening.
                    let _ = self.arrived.send(blob_hash(hash));
                }
                Err(Missed::TooLarge(size)) => {
                    log::warn!("Refused blob {hash}: it weighs {size} bytes");
                    retries.insert(hash, Retry::never());
                }
                Err(Missed::Failed(reason)) => retry_later(retries, hash, &reason),
            }
        }
        Ok(any_arrived)
    }

    /// Those in the tool's network who may have a blob: the author of the
    /// operation that names it, then everyone else who wrote in its topic.
    fn peers(&self, named_in: &NamedIn) -> Vec<EndpointId> {
        let mut authors = vec![named_in.author.clone()];
        if let Ok(others) = self.store.authors(&named_in.topic) {
            authors.extend(others);
        }
        let mut seen = HashSet::new();
        authors
            .into_iter()
            .filter(|author| *author != self.me && seen.insert(author.clone()))
            .filter_map(|author| author.parse().ok())
            .collect()
    }

    /// From the relay first, then from the first of `peers` that serves it.
    async fn fetch(&self, hash: Hash, peers: Vec<EndpointId>) -> Result<(), Missed> {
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

    /// Whether the relay holds every blob the tool needs that this device
    /// has. True without a relay: there is nobody to send to.
    async fn has_nothing_left_to_send(&self) -> bool {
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

/// Fetches the blob into `blobs` from the first of `peers` that serves it.
/// Its last chunk comes first: it says how large the blob is, verified
/// against the hash, so nobody can fill this device.
async fn fetch_capped(
    downloader: &Downloader,
    blobs: &Blobs,
    hash: Hash,
    peers: Vec<EndpointId>,
) -> Result<(), Missed> {
    let failed = |error: String| Missed::Failed(error);
    let last_chunk = GetRequest::new(
        hash,
        ChunkRangesSeq::from_ranges([ChunkRanges::last_chunk()]),
    );
    tokio::time::timeout(SIZE_TIMEOUT, downloader.download(last_chunk, peers.clone()))
        .await
        .map_err(|_| failed("it took too long to say its size".to_string()))?
        .map_err(|error| failed(error.to_string()))?;
    let held = blobs.store().observe(hash).await;
    let size = held
        .map_err(|error| failed(error.to_string()))?
        .validated_size()
        .ok_or_else(|| failed("nobody said its size".to_string()))?;
    if size > MAX_BLOB_BYTES {
        return Err(Missed::TooLarge(size));
    }
    tokio::time::timeout(FETCH_TIMEOUT, downloader.download(hash, peers))
        .await
        .map_err(|_| failed("it took too long".to_string()))?
        .map_err(|error| failed(error.to_string()))
}

/// A blob as a tool shows it.
pub struct ShownBlob {
    pub bytes: Vec<u8>,
    /// What the tool said it was when it stored it, if it was on this
    /// device.
    pub mime: Option<String>,
}

/// The blobs of one tool: what it stores and shows (`crypto.rs`), and what
/// its operations name, kept, fetched and handed to the relay while its
/// node runs.
pub struct ToolBlobs {
    pub(super) sync: BlobSync,
    iroh: iroh::Endpoint,
    /// The node's private topics: what is stored for one of them is
    /// encrypted to its space.
    pub(super) open_spaces: Arc<OpenSpaces<Envelope>>,
    /// What the tool stored, kept until the node closes: an operation that
    /// names one keeps it from then on.
    stored: Mutex<Vec<TempTag>>,
    serving_and_syncing: [AbortHandle; 2],
}

impl ToolBlobs {
    /// Serves the tool's blobs on the node's endpoint and keeps them in
    /// step with what the tool needs, until stopped. Whoever is not in the
    /// tool's network does not even speak its blobs protocol, as p2panda
    /// names it after the network, and nothing is taken from anyone who
    /// pushes.
    pub(crate) async fn start(
        blobs: Blobs,
        store: &ToolStore,
        p2panda: &p2panda::Node,
        relay: Option<Arc<dyn BlobRelay>>,
        me: &str,
        open_spaces: Arc<OpenSpaces<Envelope>>,
    ) -> Result<Self, ToolNodeError> {
        let spawn_error = |error: String| ToolNodeError::Spawn(error);
        let endpoint = p2panda
            .endpoint()
            .map_err(|error| spawn_error(error.to_string()))?;
        let iroh = endpoint
            .endpoint()
            .await
            .map_err(|error| spawn_error(error.to_string()))?;
        let mask = EventMask {
            connected: ConnectMode::None,
            get: RequestMode::Intercept,
            get_many: RequestMode::Intercept,
            push: RequestMode::Intercept,
            observe: ObserveMode::Intercept,
            ..EventMask::DEFAULT
        };
        let (events, requests) = EventSender::channel(64, mask);
        let protocol = BlobsProtocol::new(blobs.store(), Some(events));
        endpoint
            .accept(iroh_blobs::ALPN, protocol)
            .await
            .map_err(|error| spawn_error(error.to_string()))?;
        let mut dialing = connection_pool::Options::default();
        dialing.connect_timeout = CONNECT_TIMEOUT;
        let downloader = Downloader::builder(blobs.store(), &iroh)
            .alpn(blobs_alpn_in(store.tool().network_id()))
            .pool_options(dialing)
            .build();
        let sync = BlobSync {
            blobs,
            store: store.clone(),
            me: me.to_string(),
            relay,
            downloader,
            arrived: broadcast::channel(256).0,
            on_relay: Arc::default(),
        };
        let serving = tokio::spawn(sync.clone().serve(requests));
        let syncing = tokio::spawn(sync.clone().run());
        Ok(ToolBlobs {
            sync,
            iroh,
            open_spaces,
            stored: Mutex::default(),
            serving_and_syncing: [serving.abort_handle(), syncing.abort_handle()],
        })
    }

    pub(crate) fn stop(&self) {
        for task in &self.serving_and_syncing {
            task.abort();
        }
        self.stored().clear();
    }

    fn stored(&self) -> std::sync::MutexGuard<'_, Vec<TempTag>> {
        self.stored
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn keep_until_closed(&self, stored: TempTag) {
        self.stored().push(stored);
    }

    /// Each blob that arrives on this device from someone else.
    pub fn arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.sync.arrived.subscribe()
    }

    /// The blob store every tool on the device shares, where this tool's
    /// blobs and bundles are.
    pub fn device(&self) -> &Blobs {
        &self.sync.blobs
    }

    /// Hands every blob of the bundle to the relay, whether the tool's
    /// versions name it or not: a link may name any bundle this device
    /// runs. Refused without a relay.
    pub async fn upload_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        let sync = &self.sync;
        let relay = sync
            .relay
            .as_ref()
            .ok_or_else(|| ToolNodeError::Relay("there is no relay".to_string()))?;
        for hash in sync.blobs.bundle_blobs(bundle).await {
            if sync.on_relay().contains(&hash) {
                continue;
            }
            upload_blob(&sync.blobs, relay.as_ref(), hash)
                .await
                .map_err(|error| ToolNodeError::Relay(error.to_string()))?;
            sync.on_relay().insert(hash);
        }
        Ok(())
    }

    /// Whether the relay holds every blob the tool needs that this device
    /// has.
    pub(crate) async fn has_nothing_left_to_send(&self) -> bool {
        self.sync.has_nothing_left_to_send().await
    }

    /// Where others in the tool's network dial this node.
    pub(crate) fn endpoint_addr(&self) -> EndpointAddr {
        self.iroh.addr()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn store() -> (tempfile::TempDir, Blobs) {
        let folder = tempfile::tempdir().unwrap();
        let blobs = Blobs::open(folder.path()).await.unwrap();
        (folder, blobs)
    }

    async fn endpoint() -> iroh::Endpoint {
        iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
            .bind()
            .await
            .unwrap()
    }

    /// Whoever serves a blob, a device learns its size before it fetches
    /// it.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_blob_over_the_cap_is_refused_before_it_is_fetched() {
        let (_theirs, provider_blobs) = store().await;
        let too_large = vec![1u8; MAX_BLOB_BYTES as usize + 1];
        let kept = provider_blobs.put(too_large).await.unwrap();
        let fits = provider_blobs.put(b"a picture".to_vec()).await.unwrap();
        let provider = endpoint().await;
        let _router = iroh::protocol::Router::builder(provider.clone())
            .accept(
                iroh_blobs::ALPN,
                BlobsProtocol::new(provider_blobs.store(), None),
            )
            .spawn();
        let (_ours, blobs) = store().await;
        let me = endpoint().await;
        // No address lookup here, as the tool's network has.
        let _connected = me.connect(provider.addr(), iroh_blobs::ALPN).await.unwrap();
        let downloader = Downloader::new(blobs.store(), &me);
        let peers = vec![provider.id()];

        let refused = fetch_capped(&downloader, &blobs, kept.hash(), peers.clone()).await;
        assert!(matches!(refused, Err(Missed::TooLarge(_))));
        assert_eq!(blobs.size(kept.hash()).await, None);
        // Only its last chunk came.
        let held = blobs.store().observe(kept.hash()).await.unwrap();
        assert!(!held.is_complete());

        assert!(
            fetch_capped(&downloader, &blobs, fits.hash(), peers)
                .await
                .is_ok()
        );
        assert!(blobs.has(fits.hash()).await);
    }
}

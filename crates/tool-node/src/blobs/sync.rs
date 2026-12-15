//! A tool's blobs on the move: its node serves the blobs the tool's
//! operations name to whoever is in its network (`serving.rs`), keeps them
//! for as long as an operation names them (`keeping.rs`), and fetches those
//! named by what it receives, from the relay, from the operation's author
//! and from others in the network (`fetching.rs`). Handing them to the relay
//! goes with the operations that name them (`relay.rs`).

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard},
    time::Instant,
};

use iroh::EndpointAddr;
use iroh_blobs::{
    BlobsProtocol, Hash,
    api::TempTag,
    provider::events::{ConnectMode, EventMask, EventSender, ObserveMode, RequestMode},
};
use tokio::{
    sync::{Notify, broadcast},
    task::AbortHandle,
};
use tool::{BlobHash, BundleHash};

use super::{MAX_BLOB_BYTES, fetching::Wanted};
use crate::{
    Blobs, Envelope, OperationsStore, ToolNodeError, ToolStore,
    relay::{BlobRelay, upload_blob},
    spaces::OpenSpaces,
};

#[derive(Default)]
pub(super) struct State {
    pub(super) wanted: HashMap<Hash, Wanted>,
    /// Blobs a tool stored that no operation names yet.
    pub(super) unnamed: HashMap<Hash, (TempTag, Instant)>,
    /// What a bundle holds besides itself: served with it.
    pub(super) in_bundles: HashSet<Hash>,
}

/// The node's side of its blobs. Cheap to clone.
#[derive(Clone)]
pub(crate) struct BlobSync {
    pub blobs: Blobs,
    pub(super) store: ToolStore,
    pub(super) endpoint: p2panda::Endpoint,
    pub iroh: iroh::Endpoint,
    pub(super) relay: Option<Arc<dyn BlobRelay>>,
    pub(super) me: String,
    state: Arc<Mutex<State>>,
    pub(super) want_more: Arc<Notify>,
    pub(super) arrived: broadcast::Sender<BlobHash>,
}

impl BlobSync {
    /// Serves blobs on the tool's endpoint: whoever is not in its network
    /// does not even speak its protocol there, as it is named after the
    /// network. Only blobs its operations name are served, and nothing is
    /// taken from anyone who pushes.
    pub async fn start(
        blobs: Blobs,
        store: ToolStore,
        endpoint: p2panda::Endpoint,
        relay: Option<Arc<dyn BlobRelay>>,
        me: String,
    ) -> Result<(Self, tokio::task::JoinHandle<()>), String> {
        let iroh = endpoint.endpoint().await.map_err(|e| e.to_string())?;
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
            .map_err(|e| e.to_string())?;
        let (arrived, _) = broadcast::channel(256);
        let sync = BlobSync {
            blobs,
            store,
            endpoint,
            iroh,
            relay,
            me,
            state: Arc::default(),
            want_more: Arc::default(),
            arrived,
        };
        sync.want_what_is_named();
        let serving = tokio::spawn(sync.clone().serve(requests));
        Ok((sync, serving))
    }

    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Each blob that arrives on this device, from whoever had it.
    pub fn arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.arrived.subscribe()
    }

    /// Refused unless every one of the blobs is on this device.
    pub async fn has_all(&self, blobs: &[BlobHash]) -> Result<(), ToolNodeError> {
        for blob in blobs {
            if !self.blobs.has(*blob).await {
                return Err(ToolNodeError::Blobs(format!(
                    "the blob {blob} is not on this device"
                )));
            }
        }
        Ok(())
    }
}

/// A blob as a tool shows it.
pub struct ShownBlob {
    pub bytes: Vec<u8>,
    /// What the tool said it was when it stored it, if it was on this
    /// device.
    pub mime: Option<String>,
}

/// The blobs of one tool: what it stores and shows, and what its
/// operations name, kept and fetched while its node runs.
pub struct ToolBlobs {
    pub(crate) sync: BlobSync,
    pub(crate) operations: OperationsStore,
    /// The node's private topics: what one of them names is encrypted to
    /// its space.
    pub(crate) open_spaces: Arc<OpenSpaces<Envelope>>,
    serving_and_fetching: [AbortHandle; 2],
}

impl ToolBlobs {
    /// Serves the tool's blobs on the node's endpoint and fetches the ones
    /// its operations name, until stopped.
    pub(crate) async fn start(
        blobs: Blobs,
        store: &ToolStore,
        p2panda: &p2panda::Node,
        relay: Option<Arc<dyn BlobRelay>>,
        me: &str,
        open_spaces: Arc<OpenSpaces<Envelope>>,
    ) -> Result<Self, ToolNodeError> {
        let endpoint = p2panda
            .endpoint()
            .map_err(|error| ToolNodeError::Spawn(error.to_string()))?;
        let operations = store.operations.clone();
        let (sync, serving) =
            BlobSync::start(blobs, store.clone(), endpoint, relay, me.to_string())
                .await
                .map_err(ToolNodeError::Spawn)?;
        let fetching = tokio::spawn(sync.clone().fetch_wanted());
        Ok(ToolBlobs {
            sync,
            operations,
            open_spaces,
            serving_and_fetching: [serving.abort_handle(), fetching.abort_handle()],
        })
    }

    pub(crate) fn stop(&self) {
        for task in &self.serving_and_fetching {
            task.abort();
        }
    }

    /// Keeps bytes the tool stored, `mime` saying what they are; gives
    /// their hash. They are kept for a while, and for good once an
    /// operation names them.
    pub async fn store(&self, bytes: Vec<u8>, mime: &str) -> Result<BlobHash, ToolNodeError> {
        // Room for it to be encrypted, if it goes to a private topic.
        let room = MAX_BLOB_BYTES as usize - crate::spaces::blob_crypto::ENCRYPTION_OVERHEAD;
        if bytes.len() > room {
            return Err(ToolNodeError::Blobs(format!(
                "a blob may weigh {room} bytes"
            )));
        }
        let hash = self
            .sync
            .keep_unnamed(bytes)
            .await
            .map_err(|error| ToolNodeError::Blobs(error.to_string()))?;
        self.operations.set_blob_type(&hash, mime)?;
        Ok(hash)
    }

    /// A blob the tool shows: one it stored, or one an operation names,
    /// once it is on this device.
    pub async fn read(&self, hash: &BlobHash) -> Result<Option<ShownBlob>, ToolNodeError> {
        let Some(bytes) = self.sync.blobs.read(hash).await else {
            return Ok(None);
        };
        let bytes = self.readable(hash, bytes).await?;
        let mime = self.operations.blob_type(hash)?;
        Ok(Some(ShownBlob { bytes, mime }))
    }

    /// Each blob that arrives on this device from someone else.
    pub fn arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.sync.arrived()
    }

    /// The blob store every tool on the device shares, where this tool's
    /// blobs and bundles are.
    pub fn device(&self) -> &Blobs {
        &self.sync.blobs
    }

    /// Hands every blob of the bundle to the relay. Refused without a relay.
    pub async fn upload_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        let relay = self
            .sync
            .relay
            .as_ref()
            .ok_or_else(|| ToolNodeError::Relay("there is no relay".to_string()))?;
        let blobs = self.device();
        for hash in blobs.bundle_blobs(bundle).await {
            upload_blob(blobs, relay.as_ref(), hash)
                .await
                .map_err(|error| ToolNodeError::Relay(error.to_string()))?;
        }
        Ok(())
    }

    /// Where others in the tool's network dial this node.
    pub(crate) fn endpoint_addr(&self) -> EndpointAddr {
        self.sync.iroh.addr()
    }
}

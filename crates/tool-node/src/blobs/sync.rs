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
use tokio::sync::{Notify, broadcast};
use tool::{BlobHash, BundleHash};

use super::{MAX_BLOB_BYTES, fetching::Wanted};
use crate::{Blobs, ToolNode, ToolNodeError, ToolStore, relay::BlobRelay};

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
}

/// A blob as a tool shows it.
pub struct ShownBlob {
    pub bytes: Vec<u8>,
    /// What the tool said it was when it stored it, if it was on this
    /// device.
    pub mime: Option<String>,
}

impl ToolNode {
    /// Keeps bytes the tool stored, `mime` saying what they are; gives
    /// their hash. They are kept for a while, and for good once an
    /// operation names them.
    pub async fn store_blob(&self, bytes: Vec<u8>, mime: &str) -> Result<BlobHash, ToolNodeError> {
        // Room for it to be encrypted, if it goes to a private topic.
        let room = MAX_BLOB_BYTES as usize - crate::spaces::blob_crypto::ENCRYPTION_OVERHEAD;
        if bytes.len() > room {
            return Err(ToolNodeError::Blobs(format!(
                "a blob may weigh {room} bytes"
            )));
        }
        let hash = self
            .blob_sync
            .keep_unnamed(bytes)
            .await
            .map_err(|error| ToolNodeError::Blobs(error.to_string()))?;
        self.store().operations.set_blob_type(&hash, mime)?;
        Ok(hash)
    }

    /// A blob the tool shows: one it stored, or one an operation names,
    /// once it is on this device.
    pub async fn blob(&self, hash: &BlobHash) -> Result<Option<ShownBlob>, ToolNodeError> {
        let Some(bytes) = self.blob_sync.blobs.read(hash).await else {
            return Ok(None);
        };
        let bytes = self.readable(hash, bytes).await?;
        let mime = self.store().operations.blob_type(hash)?;
        Ok(Some(ShownBlob { bytes, mime }))
    }

    /// Each blob that arrives on this device from someone else.
    pub fn blobs_arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.blob_sync.arrived()
    }

    /// Where others in the tool's network dial this node.
    pub fn endpoint_addr(&self) -> EndpointAddr {
        self.blob_sync.iroh.addr()
    }

    /// The device's blob store.
    pub fn blobs(&self) -> &Blobs {
        &self.blob_sync.blobs
    }

    /// Refused unless the whole bundle is on this device.
    pub(crate) async fn has_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        match self.blobs().read_bundle(bundle).await {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(ToolNodeError::Blobs(format!(
                "the bundle {bundle} is not on this device"
            ))),
            Err(error) => Err(ToolNodeError::Blobs(error.to_string())),
        }
    }
}

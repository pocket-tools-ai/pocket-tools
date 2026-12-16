//! The blobs of one tool, as the node hands them out: what the tool stores
//! and shows (`crypto.rs`), and the sync that keeps what its operations
//! name (`sync.rs`), for as long as the node runs.

use std::sync::{Arc, Mutex};

use iroh::EndpointAddr;
use iroh_blobs::{
    BlobsProtocol,
    api::TempTag,
    provider::events::{ConnectMode, EventMask, EventSender, ObserveMode, RequestMode},
};
use tokio::{sync::broadcast, task::AbortHandle};
use tool::{Author, BlobHash, BundleHash};
use tool_store::ToolStore;

use super::sync::BlobSync;
use crate::{Blobs, Envelope, ToolNodeError, relay::BlobRelay, spaces::OpenSpaces};

/// A blob as a tool shows it.
pub struct ShownBlob {
    pub bytes: Vec<u8>,
    /// What the tool said it was when it stored it, if it was on this
    /// device.
    pub mime: Option<String>,
}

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
        me: Author,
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
        let sync = BlobSync::new(blobs, store, me, relay, &iroh);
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
        self.sync.arrived()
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
        self.sync.upload_bundle(bundle).await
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

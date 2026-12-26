//! The blobs of one tool, as the node hands them out: what the tool stores
//! and shows, and the sync that keeps what its operations name (`sync.rs`),
//! for as long as the node runs.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use iroh_blobs::{
    BlobsProtocol,
    api::TempTag,
    provider::events::{ConnectMode, EventMask, EventSender, ObserveMode, RequestMode},
};
use tokio::sync::broadcast::{self, error::RecvError};
use tool::{Author, BlobHash, BundleHash, ToolBundle, TopicId};
use tool_relay::BlobRelay;
use tool_store::{MAX_BLOB_BYTES, StoredBlob, ToolStore};

use super::{blob_hash, sync::BlobSync};
use crate::{
    Blobs, ToolNodeError,
    open_topic::{Task, spawn},
};

/// A blob as a tool shows it.
pub struct ShownBlob {
    pub bytes: Vec<u8>,
    /// What the tool said it was when it stored it, if it was on this
    /// device.
    pub mime: Option<String>,
}

/// A blob as this device keeps it: one of a private topic is encrypted to
/// the topic's space.
pub(crate) struct BlobAsStored {
    pub bytes: Vec<u8>,
    pub mime: Option<String>,
    pub of_topic: Option<TopicId>,
}

pub struct ToolBlobs {
    sync: BlobSync,
    /// What the tool stored, kept until the node closes: an operation that
    /// names one keeps it from then on.
    stored: Mutex<Vec<TempTag>>,
    serving_and_syncing: [Task; 2],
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
    ) -> Result<Self, ToolNodeError> {
        let endpoint = p2panda.endpoint().map_err(ToolNodeError::spawn)?;
        let iroh = endpoint.endpoint().await.map_err(ToolNodeError::spawn)?;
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
            .map_err(ToolNodeError::spawn)?;
        let sync = BlobSync::new(blobs, store, me, relay, &iroh);
        let serving = spawn(sync.clone().serve(requests));
        let syncing = spawn(sync.clone().run());
        Ok(ToolBlobs {
            sync,
            stored: Mutex::default(),
            serving_and_syncing: [serving, syncing],
        })
    }

    /// Stops before the node lets go of it, which may be later: what the
    /// tool stored and no operation names is let go of too.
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

    /// Keeps bytes the tool stored until the node closes, and for good once
    /// an operation names them; gives the hash it names them by.
    pub(crate) async fn store(
        &self,
        bytes: Vec<u8>,
        stored: &StoredBlob,
    ) -> Result<BlobHash, ToolNodeError> {
        if bytes.len() as u64 > MAX_BLOB_BYTES {
            return Err(ToolNodeError::BlobTooLarge);
        }
        let kept = self.sync.blobs.put(bytes).await;
        let kept = kept.map_err(ToolNodeError::blobs)?;
        let hash = blob_hash(kept.hash());
        self.stored().push(kept);
        self.sync
            .store
            .stored_blobs
            .save_stored_blob(&hash, stored)?;
        Ok(hash)
    }

    /// A blob the tool stored, or one an operation names, once it is on
    /// this device. The device's other blobs, other tools' among them, are
    /// none of the tool's.
    pub(crate) async fn read_stored_or_named(
        &self,
        hash: &BlobHash,
    ) -> Result<Option<BlobAsStored>, ToolNodeError> {
        let store = &self.sync.store;
        let stored = store.stored_blobs.get(hash)?;
        let of_topic = match &stored {
            Some(stored) => stored.private_topic,
            // It arrived from someone else: the operation that names it
            // says where it belongs.
            None => match store.topic_naming_blob(hash)? {
                Some(topic) => Some(topic),
                None => return Ok(None),
            },
        };
        let Some(bytes) = self.sync.blobs.read(hash).await else {
            return Ok(None);
        };
        Ok(Some(BlobAsStored {
            bytes,
            mime: stored.map(|stored| stored.mime),
            of_topic,
        }))
    }

    /// Each blob that arrives on this device from someone else.
    pub fn arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.sync.arrived()
    }

    /// The blob store every tool on the device shares, where this tool's
    /// blobs and bundles are.
    pub fn blobs_of_every_tool(&self) -> &Blobs {
        &self.sync.blobs
    }

    /// The bundle, once all of it is on this device: what a version or a
    /// request names is fetched as the operation arrives, from whoever wrote
    /// it or from the relay. Nothing if it takes longer than `timeout`.
    pub(crate) async fn bundle_once_arrived(
        &self,
        bundle: BundleHash,
        timeout: Duration,
    ) -> Option<ToolBundle> {
        // Listening before the first read, so nothing in between is missed.
        let mut arrivals = self.arrived();
        let arrived = async {
            loop {
                if let Ok(Some(files)) = self.blobs_of_every_tool().read_bundle(bundle).await {
                    return files;
                }
                if let Err(RecvError::Closed) = arrivals.recv().await {
                    std::future::pending::<()>().await;
                }
            }
        };
        tokio::time::timeout(timeout, arrived).await.ok()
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
}

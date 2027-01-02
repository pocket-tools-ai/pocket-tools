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

pub struct ShownBlob {
    pub bytes: Vec<u8>,
    /// None if the blob came from someone else.
    pub mime: Option<String>,
}

/// Its bytes are encrypted if it is of a private group.
pub(crate) struct BlobAsStored {
    pub bytes: Vec<u8>,
    pub mime: Option<String>,
    pub of_topic: Option<TopicId>,
}

pub struct ToolBlobs {
    sync: BlobSync,
    /// Keeps what the tool stored until the node closes: an operation that names
    /// one keeps it from then on.
    stored: Mutex<Vec<TempTag>>,
    serving_and_syncing: [Task; 2],
}

impl ToolBlobs {
    /// p2panda names the blobs protocol after the tool's network, so nobody
    /// outside it can even speak it.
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

    /// The node may be dropped later, so what is kept only until it closes is let
    /// go of here.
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

    /// None for the device's other blobs, other tools' among them.
    pub(crate) async fn read_stored_or_named(
        &self,
        hash: &BlobHash,
    ) -> Result<Option<BlobAsStored>, ToolNodeError> {
        let store = &self.sync.store;
        let stored = store.stored_blobs.get(hash)?;
        let of_topic = match &stored {
            Some(stored) => stored.private_group,
            // It arrived from someone else.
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

    pub fn arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.sync.arrived()
    }

    pub fn blobs_of_every_tool(&self) -> &Blobs {
        &self.sync.blobs
    }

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

    /// Also a bundle no version names: a link may name any this device runs.
    pub async fn upload_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        self.sync.upload_bundle(bundle).await
    }

    pub(crate) async fn has_nothing_left_to_send(&self) -> bool {
        self.sync.has_nothing_left_to_send().await
    }
}

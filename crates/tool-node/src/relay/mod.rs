//! What the node does with the relay the app hands it (`tool-relay` says
//! what a relay is): it hands it blobs and takes them from it.

pub(crate) mod sync;

use std::sync::Arc;

use iroh_blobs::{Hash as IrohHash, protocol::ChunkRanges};
use p2panda::VerifyingKey;
use p2panda_store::SqliteStore;
use tool::TopicId;
pub use tool_relay::{
    AuthorLog, BlobRelay, Heights, OperationRelay, RelayedOperation, Relays, Synced, encoded_length,
};

use crate::{
    Blobs, ToolNodeError, ToolStore,
    blobs::{MAX_BLOB_BYTES, blob_hash, upload::upload_named_in_log},
    envelope::p2panda_topic,
    peers::Peers,
};
use sync::{Imports, RelayHooks, RelaySync};

/// Hands the blob to the relay, unless it has it.
pub(crate) async fn upload_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), anyhow::Error> {
    if relay.size(&blob_hash(hash)).await?.is_some() {
        return Ok(());
    }
    let encoded = blobs
        .store()
        .export_bao(hash, ChunkRanges::all())
        .bao_to_vec()
        .await?;
    relay.put(&blob_hash(hash), encoded.into()).await
}

/// Why a blob could not be fetched from someone.
pub(crate) enum Missed {
    /// Larger than any blob may be: nobody is asked for it again.
    TooLarge(u64),
    Failed(String),
}

/// Takes the blob from the relay into `blobs`, asking its size first, so
/// nobody can fill this device, and checking every chunk against the hash.
pub(crate) async fn download_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), Missed> {
    let failed = |error: anyhow::Error| Missed::Failed(error.to_string());
    let blob = blob_hash(hash);
    let Some(size) = relay.size(&blob).await.map_err(failed)? else {
        return Err(Missed::Failed("the relay does not have it".to_string()));
    };
    if size > MAX_BLOB_BYTES {
        return Err(Missed::TooLarge(size));
    }
    let Some(encoded) = relay
        .get(&blob, encoded_length(size))
        .await
        .map_err(failed)?
    else {
        return Err(Missed::Failed("the relay does not have it".to_string()));
    };
    blobs
        .store()
        .import_bao_bytes(hash, ChunkRanges::all(), encoded)
        .await
        .map_err(|error| Missed::Failed(format!("it does not match its hash: {error}")))
}

/// The node's one sync with the relay, as each of its parts reaches it.
/// Without a relay, nothing of this does anything. Cheap to clone: every
/// clone is the same sync.
#[derive(Clone)]
pub(crate) struct NodeRelay(Option<Arc<RelaySync>>);

impl NodeRelay {
    /// Starts keeping the tool in step with `relays`, if given: a log's
    /// blobs reach the relay before its operations do, and whoever wrote
    /// what comes from it is dialed through `peers`.
    pub(crate) fn start(
        relays: Option<Relays>,
        store: &ToolStore,
        blobs: &Blobs,
        logs: &SqliteStore,
        peers: Option<Arc<Peers>>,
    ) -> Self {
        NodeRelay(relays.map(|relays| {
            let (store, blobs, blob_relay) = (store.clone(), blobs.clone(), relays.blobs);
            let hooks = RelayHooks {
                before_upload: Box::new(move |topic, log, from| {
                    let (store, blobs, relay) = (store.clone(), blobs.clone(), blob_relay.clone());
                    Box::pin(async move {
                        upload_named_in_log(&store, &blobs, relay.as_ref(), topic, log, from).await
                    })
                }),
                heard_from: Box::new(move |author| {
                    let peers = peers.clone();
                    Box::pin(async move {
                        if let Some(peers) = peers {
                            peers.meet(author).await;
                        }
                    })
                }),
            };
            Arc::new(RelaySync::start(relays.operations, logs.clone(), hooks))
        }))
    }

    /// From now on the topic is kept in step with the relay too.
    pub(crate) fn add(&self, topic_id: TopicId, importer: impl Imports + 'static) {
        if let Some(relay) = &self.0 {
            relay.add(p2panda_topic(&topic_id), importer);
        }
    }

    /// Syncs without waiting for the next round.
    pub(crate) fn nudge(&self) {
        if let Some(relay) = &self.0 {
            relay.nudge();
        }
    }

    /// Whether the relay holds all `author` published in the tool, and with
    /// it the blobs it names. False without a relay.
    pub(crate) async fn holds_all_of(&self, author: VerifyingKey) -> Result<bool, ToolNodeError> {
        match &self.0 {
            Some(relay) => relay.holds_all_of(author).await,
            None => Ok(false),
        }
    }

    pub(crate) fn stop(&self) {
        if let Some(relay) = &self.0 {
            relay.stop();
        }
    }
}

//! What the node does with the relay the app hands it (`tool-relay` says
//! what a relay is): it hands it blobs and takes them from it.

pub(crate) mod sync;

use iroh_blobs::{Hash as IrohHash, protocol::ChunkRanges};
pub use tool_relay::{
    AuthorLog, BlobRelay, Heights, OperationRelay, RelayedOperation, Relays, Synced, encoded_length,
};

use crate::{
    Blobs,
    blobs::{MAX_BLOB_BYTES, blob_hash},
};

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

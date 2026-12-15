//! Installing from a link: the bundle it names comes from the relay, before
//! there is a tool to have a node.

use std::collections::HashSet;

use futures::{StreamExt, TryStreamExt};
use iroh_blobs::{Hash, hashseq::HashSeq};
use tool::{BundleHash, ToolBundle};

use super::{
    iroh_hash,
    relay::{Missed, download_blob},
};
use crate::{Blobs, relay::BlobRelay};

/// Each may weigh as much as a blob may, all in memory until it is checked.
const FILES_FETCHED_AT_ONCE: usize = 6;

/// The bundle a link names, fetched from the relay: its list, then the
/// files this device lacks, a few at a time.
pub async fn fetch_bundle_from_relay(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    bundle: BundleHash,
) -> Result<ToolBundle, String> {
    let root = iroh_hash(bundle);
    let missed = |missed: Missed| match missed {
        Missed::TooLarge(size) => format!("a blob of it weighs {size} bytes"),
        Missed::Failed(reason) => reason,
    };
    if !blobs.has(root).await {
        download_blob(blobs, relay, root).await.map_err(missed)?;
    }
    // Files with the same contents are one blob, fetched once.
    let files: HashSet<Hash> = links(blobs, root)
        .await
        .map_err(missed)?
        .into_iter()
        .collect();
    futures::stream::iter(files)
        .map(|file| async move {
            if blobs.has(file).await {
                return Ok(());
            }
            download_blob(blobs, relay, file).await
        })
        .buffer_unordered(FILES_FETCHED_AT_ONCE)
        .try_collect::<()>()
        .await
        .map_err(missed)?;
    blobs
        .read_bundle(bundle)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "it is not a bundle".to_string())
}

/// What a bundle's list names: the blob with the names in it, then each
/// file.
async fn links(blobs: &Blobs, root: Hash) -> Result<Vec<Hash>, Missed> {
    let links = blobs
        .store()
        .get_bytes(root)
        .await
        .map_err(|error| Missed::Failed(error.to_string()))?;
    Ok(HashSeq::try_from(links)
        .map_err(|_| Missed::Failed("it is not a bundle".to_string()))?
        .iter()
        .collect())
}

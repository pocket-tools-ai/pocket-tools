//! Installing from a link: the bundle it names comes from the relay, before
//! there is a tool to have a node.

use iroh_blobs::{Hash, hashseq::HashSeq};
use tool::{BundleHash, ToolBundle};

use super::iroh_hash;
use crate::{
    Blobs,
    relay::{BlobRelay, Missed, download_blob},
};

/// The bundle a link names, fetched from the relay: its list, then each file
/// this device lacks, each asked its size first.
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
    for link in links(blobs, root).await.map_err(missed)? {
        if !blobs.has(link).await {
            download_blob(blobs, relay, link).await.map_err(missed)?;
        }
    }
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

//! For installing from a link, before there is a tool to have a node.

use std::collections::HashSet;

use futures::{StreamExt, TryStreamExt};
use iroh_blobs::Hash;
use tool::{BundleHash, ToolBundle};
use tool_relay::BlobRelay;

use super::{iroh_hash, relay::download_blob};
use crate::Blobs;

/// Each may weigh as much as a blob may, all in memory until it is checked.
const FILES_FETCHED_AT_ONCE: usize = 6;

pub async fn fetch_bundle_from_relay(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    bundle: BundleHash,
) -> Result<ToolBundle, String> {
    let root = iroh_hash(bundle);
    if !blobs.has(root).await {
        download_blob(blobs, relay, root).await?;
    }
    // Files with the same contents are one blob.
    let files: HashSet<Hash> = blobs.bundle_blobs(bundle).await.into_iter().collect();
    futures::stream::iter(files)
        .map(|file| async move {
            if blobs.has(file).await {
                return Ok(());
            }
            download_blob(blobs, relay, file).await
        })
        .buffer_unordered(FILES_FETCHED_AT_ONCE)
        .try_collect::<()>()
        .await?;
    blobs
        .read_bundle(bundle)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "it is not a bundle".to_string())
}

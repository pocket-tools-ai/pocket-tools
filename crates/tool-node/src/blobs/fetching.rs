//! Installing from a link: the bundle it names comes from the relay, before
//! there is a tool to have a node.

use std::collections::HashSet;

use futures::{StreamExt, TryStreamExt};
use iroh_blobs::Hash;
use tool::{BundleHash, ToolBundle};
use tool_relay::BlobRelay;

use super::relay::download_blob;
use crate::Blobs;

/// Each may weigh as much as a blob may, all in memory until it is checked.
const FILES_FETCHED_AT_ONCE: usize = 6;

/// The bundle a link names, fetched from the relay: its list, then its
/// parts' lists, then the files this device lacks, a few at a time.
pub async fn fetch_bundle_from_relay(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    bundle: BundleHash,
) -> Result<ToolBundle, String> {
    loop {
        // What arrives may be a list, which says what else there is. Files
        // with the same contents are one blob, fetched once.
        let known: HashSet<Hash> = blobs.bundle_blobs(bundle).await.into_iter().collect();
        let mut missing = Vec::new();
        for blob in known {
            if !blobs.has(blob).await {
                missing.push(blob);
            }
        }
        if missing.is_empty() {
            break;
        }
        futures::stream::iter(missing)
            .map(|blob| download_blob(blobs, relay, blob))
            .buffer_unordered(FILES_FETCHED_AT_ONCE)
            .try_collect::<()>()
            .await?;
    }
    blobs
        .read_bundle(bundle)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "it is not a bundle".to_string())
}

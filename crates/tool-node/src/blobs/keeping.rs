//! What this node keeps: a blob stays on the device for as long as an
//! operation names it, and one a tool just stored for a while before that.

use std::time::{Duration, Instant};

use tool::{BlobHash, BundleHash};

use super::{MAX_BLOB_BYTES, blob_hash, collection_root, iroh_hash, op_tag, sync::BlobSync};

/// How long a blob a tool stored waits for an operation to name it.
const UNNAMED_FOR: Duration = Duration::from_secs(60 * 60);

impl BlobSync {
    /// Keeps bytes a tool stored, for a while: an operation that names them
    /// keeps them from then on.
    pub async fn keep_unnamed(&self, bytes: Vec<u8>) -> std::io::Result<BlobHash> {
        if bytes.len() as u64 > MAX_BLOB_BYTES {
            return Err(std::io::Error::other(format!(
                "a blob may weigh {MAX_BLOB_BYTES} bytes"
            )));
        }
        let kept = self.blobs.put(bytes).await?;
        let hash = kept.hash();
        let now = Instant::now();
        let mut state = self.state();
        state
            .unnamed
            .retain(|_, (_, since)| now.duration_since(*since) < UNNAMED_FOR);
        state.unnamed.insert(hash, (kept, now));
        Ok(blob_hash(hash))
    }

    /// Keeps the blobs an operation names, for as long as it is kept: each
    /// a bundle with all its files, if the operation is of the versions
    /// topic.
    pub async fn keep_named(&self, op: &str, names_bundles: bool, blobs: &[BlobHash]) {
        let network = self.store.tool().network_id();
        for blob in blobs {
            let content = if names_bundles {
                collection_root(BundleHash::from(*blob.as_bytes()))
            } else {
                iroh_hash(*blob).into()
            };
            if let Err(error) = self.blobs.tag(op_tag(network, op, *blob), content).await {
                log::warn!("Could not keep blob {blob}: {error}");
            }
            if names_bundles {
                self.serve_bundle(BundleHash::from(*blob.as_bytes())).await;
            }
            self.state().unnamed.remove(&iroh_hash(*blob));
        }
    }

    /// Lets go of the blobs an operation named.
    pub async fn let_go(&self, op: &str, blobs: &[BlobHash]) {
        let network = self.store.tool().network_id();
        for blob in blobs {
            let _ = self.blobs.untag(op_tag(network, op, *blob)).await;
        }
    }

    async fn serve_bundle(&self, bundle: BundleHash) {
        let held = self.blobs.bundle_blobs(bundle).await;
        self.state().in_bundles.extend(held);
    }
}

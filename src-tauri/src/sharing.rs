//! Getting a tool from a link. A link names a bundle, which reached the
//! relay with the version that names it; any phone fetches it from there
//! like any blob, file by file, into this device's blobs.

use std::sync::Arc;

use tool::{BundleHash, ToolBundle};
use tool_node::{BlobRelay, Blobs};

#[derive(thiserror::Error, Debug)]
pub enum SharingError {
    #[error("there is no relay to share tools through")]
    NoRelay,
    #[error("the tool could not be fetched: {0}")]
    Fetch(String),
}

#[derive(Clone)]
pub struct Sharing {
    blobs: Blobs,
    relay: Option<Arc<dyn BlobRelay>>,
}

impl Sharing {
    /// Fetches tools from `relay` into `blobs`.
    pub fn new(blobs: Blobs, relay: Option<Arc<dyn BlobRelay>>) -> Self {
        Sharing { blobs, relay }
    }

    /// The bundle a link names, fetched from the relay into this device's
    /// blobs, which keep it only once it is installed. Check it before
    /// installing it: whoever shared it may not have.
    pub async fn fetch(&self, bundle: BundleHash) -> Result<ToolBundle, SharingError> {
        // Installed already, or fetched before: no need for the relay, which
        // may be out of reach.
        if let Ok(Some(kept)) = self.blobs.read_bundle(bundle).await {
            return Ok(kept);
        }
        let relay = self.relay.as_deref().ok_or(SharingError::NoRelay)?;
        tool_node::fetch_bundle_from_relay(&self.blobs, relay, bundle)
            .await
            .map_err(SharingError::Fetch)
    }
}

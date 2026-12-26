//! Getting the bundle of a tool someone shared. It reached the relay with the
//! version that names it; any device fetches it from there like any blob,
//! file by file, into its own blobs.

use tool::{BundleHash, ToolBundle};

use super::ToolsRuntime;

#[derive(thiserror::Error, Debug)]
pub enum FetchSharedBundleError {
    #[error("there is no relay to share tools through")]
    NoRelay,
    #[error("the tool could not be fetched: {0}")]
    Fetch(String),
}

impl ToolsRuntime {
    /// The bundle someone shared by its hash, fetched from the relay into
    /// this device's blobs, which keep it only once it is installed. Check it
    /// before installing it: whoever shared it may not have.
    pub async fn fetch_shared_bundle(
        &self,
        bundle: BundleHash,
    ) -> Result<ToolBundle, FetchSharedBundleError> {
        // Installed already, or fetched before: no need for the relay, which
        // may be out of reach.
        if let Ok(Some(kept)) = self.blobs.read_bundle(bundle).await {
            return Ok(kept);
        }
        let relays = self
            .relays
            .as_ref()
            .ok_or(FetchSharedBundleError::NoRelay)?;
        tool_node::fetch_bundle_from_relay(&self.blobs, &*relays.blobs, bundle)
            .await
            .map_err(FetchSharedBundleError::Fetch)
    }
}

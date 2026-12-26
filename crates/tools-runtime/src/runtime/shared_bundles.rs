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
    /// Check it before installing it: whoever shared it may not have. The blobs
    /// keep it only once it is installed.
    pub async fn fetch_shared_bundle(
        &self,
        bundle: BundleHash,
    ) -> Result<ToolBundle, FetchSharedBundleError> {
        // No need for the relay, which may be out of reach.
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

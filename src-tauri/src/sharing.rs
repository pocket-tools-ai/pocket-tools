//! Getting a tool from a link. A link names a bundle, which reached the
//! mailbox with the version that names it; any phone fetches it from there
//! like any blob, file by file, into this device's blobs.

use iroh::{Endpoint, EndpointAddr};
use tool::{BundleHash, ToolBundle};
use tool_node::Blobs;

#[derive(thiserror::Error, Debug)]
pub enum SharingError {
    #[error("there is no mailbox to share tools through")]
    NoMailbox,
    #[error("the mailbox could not be reached: {0}")]
    Mailbox(String),
    #[error("the tool could not be fetched: {0}")]
    Fetch(String),
}

#[derive(Clone)]
pub struct Sharing {
    endpoint: Endpoint,
    blobs: Blobs,
    mailbox_url: Option<String>,
    http: reqwest::Client,
}

impl Sharing {
    /// `endpoint` dials the mailbox at `mailbox_url` to fetch tools into
    /// `blobs`.
    pub fn new(endpoint: Endpoint, blobs: Blobs, mailbox_url: Option<String>) -> Self {
        Sharing {
            endpoint,
            blobs,
            mailbox_url: mailbox_url.map(|url| url.trim_end_matches('/').to_string()),
            http: reqwest::Client::new(),
        }
    }

    /// The bundle a link names, fetched from the mailbox into this device's
    /// blobs, which keep it only once it is installed. Check it before
    /// installing it: whoever shared it may not have.
    pub async fn fetch(&self, bundle: BundleHash) -> Result<ToolBundle, SharingError> {
        // Installed already, or fetched before: no need for the mailbox, which
        // may have dropped it or be out of reach.
        if let Ok(Some(kept)) = self.blobs.read_bundle(bundle).await {
            return Ok(kept);
        }
        let mailbox = self.mailbox().await?;
        tool_node::fetch_bundle_from_mailbox(&self.blobs, &self.endpoint, mailbox, bundle)
            .await
            .map_err(SharingError::Fetch)
    }

    async fn mailbox(&self) -> Result<EndpointAddr, SharingError> {
        let url = self.mailbox_url.as_deref().ok_or(SharingError::NoMailbox)?;
        let health: serde_json::Value = self
            .http
            .get(format!("{url}/health"))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| SharingError::Mailbox(error.to_string()))?
            .json()
            .await
            .map_err(|error| SharingError::Mailbox(error.to_string()))?;
        serde_json::from_value(health["endpoint_addr"].clone())
            .map_err(|error| SharingError::Mailbox(format!("it gave no address: {error}")))
    }
}

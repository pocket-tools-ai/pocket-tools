//! Sharing tools through the mailbox the app already uses for operations: a
//! shared tool's zip is uploaded to it, and a link names the tool by the hash
//! of that zip, which any phone fetches from the mailbox over iroh-blobs.

use iroh::{Endpoint, EndpointAddr};
use iroh_blobs::Hash;
use tool::BundleHash;

use crate::{blobs::Blobs, links::MAX_ZIP_BYTES};

// The network the mailbox serves blobs on: Dash Chat's default, which ours
// keeps since it is started without `--network-id`.
const MAILBOX_NETWORK_ID: [u8; 32] = *b"usability, reliability, security";

#[derive(thiserror::Error, Debug)]
pub enum SharingError {
    #[error("there is no mailbox to share tools through")]
    NoMailbox,
    #[error("the mailbox could not be reached: {0}")]
    Mailbox(String),
    #[error("the tool could not be fetched: {0}")]
    Fetch(String),
    #[error("the tool is larger than {MAX_ZIP_BYTES} bytes")]
    TooLarge,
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

    /// Hands the tool's zip to the mailbox; returns the hash a link names it
    /// by. The mailbox keeps it for a week.
    pub async fn share(&self, zip: Vec<u8>) -> Result<BundleHash, SharingError> {
        let url = self.mailbox_url.as_deref().ok_or(SharingError::NoMailbox)?;
        let hash = BundleHash::of(&zip);
        self.http
            .post(format!("{url}/blobs/upload"))
            .body(zip)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| SharingError::Mailbox(error.to_string()))?;
        Ok(hash)
    }

    /// The tool a link names, fetched from the mailbox into this device's
    /// blobs, which keep it only once it is installed. Check it before
    /// installing it: whoever shared it may not have.
    pub async fn fetch(&self, hash: &BundleHash) -> Result<Vec<u8>, SharingError> {
        // Installed already, or fetched before: no need for the mailbox, which
        // may have dropped it or be out of reach.
        if let Some(zip) = self.blobs.read(hash).await {
            return Ok(zip);
        }
        let hash = Hash::from_bytes(*hash.as_bytes());
        let mailbox = self.mailbox().await?;
        let alpn = p2panda_core::Hash::digest([iroh_blobs::ALPN, &MAILBOX_NETWORK_ID].concat());
        let connection = self
            .endpoint
            .connect(mailbox, alpn.as_bytes())
            .await
            .map_err(|error| SharingError::Fetch(error.to_string()))?;
        // Asked before downloading, so a link cannot fill the phone.
        let (size, _) = iroh_blobs::get::request::get_verified_size(&connection, &hash)
            .await
            .map_err(|error| SharingError::Fetch(error.to_string()))?;
        if size > MAX_ZIP_BYTES {
            return Err(SharingError::TooLarge);
        }
        let store = self.blobs.store();
        // Until it is read: the garbage collector frees untagged blobs.
        let _kept = store
            .tags()
            .temp_tag(hash)
            .await
            .map_err(|error| SharingError::Fetch(error.to_string()))?;
        store
            .remote()
            .fetch(connection, hash)
            .complete()
            .await
            .map_err(|error| SharingError::Fetch(error.to_string()))?;
        let zip = store
            .get_bytes(hash)
            .await
            .map_err(|error| SharingError::Fetch(error.to_string()))?;
        Ok(zip.to_vec())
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

/// Each tool's node fetches the zips of its versions through the mailbox.
#[tool_node::async_trait]
impl tool_node::Bundles for Sharing {
    async fn fetch(&self, hash: &BundleHash) -> Result<Vec<u8>, String> {
        Sharing::fetch(self, hash)
            .await
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_network_is_the_mailboxes_default() {
        assert_eq!(MAILBOX_NETWORK_ID, *dashchat_utils::NETWORK_ID);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_shared_tool_is_fetched_back_from_the_mailbox() {
        let dir = tempfile::tempdir().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mailbox_url = format!("http://{}", listener.local_addr().unwrap());
        let db_path = dir.path().join("mailbox.redb");
        tokio::spawn(async move {
            let served = mailbox_server::spawn_server(
                db_path,
                listener,
                MAILBOX_NETWORK_ID,
                None,
                std::future::pending(),
            )
            .await;
            served.is_ok()
        });
        let endpoint = Endpoint::builder(iroh::endpoint::presets::Minimal)
            .bind()
            .await
            .unwrap();
        let (_blobs_folder, blobs) = crate::blobs::temporary().await;
        let sharing = Sharing::new(endpoint, blobs, Some(mailbox_url));

        let zip = b"not really a zip, which the mailbox does not mind".to_vec();
        let mut hash = None;
        // The server starts in the background.
        for _ in 0..50 {
            if let Ok(shared) = sharing.share(zip.clone()).await {
                hash = Some(shared);
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let hash = hash.expect("the mailbox took the tool");
        assert_eq!(sharing.fetch(&hash).await.unwrap(), zip);
    }
}

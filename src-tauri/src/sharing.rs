//! Moving a tool's bundle by its hash: the sharer leaves it on a mailbox, and
//! whoever opens the link fetches it from there and checks it is that bundle.
//! The mailbox crates only upload blobs that operations refer to, and someone
//! opening a link has no node yet, so this goes to the mailbox directly.

use std::{str::FromStr, time::Duration};

use iroh::{
    EndpointAddr,
    address_lookup::memory::MemoryLookup,
    endpoint::{Endpoint, presets},
};
use iroh_blobs::{Hash, api::downloader::Downloader, store::mem::MemStore};
use serde::Deserialize;

/// The network the mailbox serves blobs on; `just dev` starts it with this.
pub fn bundles_network_id() -> [u8; 32] {
    *blake3::hash(b"shared bundles").as_bytes()
}

const LINK_DOMAIN: &str = "einesdebutxaca.cat";
const LINK_PATH: &str = "/t/";
const LINK_SCHEME: &str = "einesdebutxaca://tool/";
/// What a mailbox accepts as one blob.
pub const MAX_BUNDLE_BYTES: u64 = 16 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(thiserror::Error, Debug)]
pub enum SharingError {
    #[error("the mailbox could not be reached: {0}")]
    Mailbox(String),
    #[error("the tool could not be fetched: {0}")]
    Download(String),
    #[error("what arrived is not the tool the link points to")]
    WrongBundle,
    #[error("{0} is not a link to a tool")]
    NotALink(String),
    #[error("this link has expired: ask whoever shared the tool to share it again")]
    Expired,
}

pub fn link(bundle_hash: &str) -> String {
    format!("https://{LINK_DOMAIN}{LINK_PATH}{bundle_hash}")
}

/// Reads the bundle hash out of either form of link.
pub fn bundle_hash_in(link: &str) -> Result<String, SharingError> {
    let not_a_link = || SharingError::NotALink(link.to_string());
    let https_prefix = format!("https://{LINK_DOMAIN}{LINK_PATH}");
    let trimmed = link.trim();
    let hash = trimmed
        .strip_prefix(&https_prefix)
        .or_else(|| trimmed.strip_prefix(LINK_SCHEME))
        .ok_or_else(not_a_link)?
        .trim_end_matches('/');
    Hash::from_str(hash).map_err(|_| not_a_link())?;
    Ok(hash.to_string())
}

#[derive(Deserialize)]
struct UploadResponse {
    hash: Hash,
}

#[derive(Deserialize)]
struct Stored {
    stored: bool,
}

#[derive(Deserialize)]
struct Health {
    endpoint_addr: EndpointAddr,
}

fn mailbox_error(error: impl std::fmt::Display) -> SharingError {
    SharingError::Mailbox(error.to_string())
}

fn download_error(error: impl std::fmt::Display) -> SharingError {
    SharingError::Download(error.to_string())
}

/// Leaves the bundle on the mailbox and returns its hash.
pub async fn upload(mailbox_url: &str, bundle: Vec<u8>) -> Result<String, SharingError> {
    let expected = Hash::new(&bundle);
    let response: UploadResponse = reqwest::Client::new()
        .post(format!(
            "{}/blobs/upload",
            mailbox_url.trim_end_matches('/')
        ))
        .body(bundle)
        .send()
        .await
        .map_err(mailbox_error)?
        .error_for_status()
        .map_err(mailbox_error)?
        .json()
        .await
        .map_err(mailbox_error)?;
    if response.hash != expected {
        return Err(SharingError::WrongBundle);
    }
    Ok(expected.to_hex().to_string())
}

/// Fetches the bundle with this hash from the mailbox, checked against the
/// hash as it streams in.
pub async fn download(mailbox_url: &str, bundle_hash: &str) -> Result<Vec<u8>, SharingError> {
    let hash =
        Hash::from_str(bundle_hash).map_err(|_| SharingError::NotALink(bundle_hash.to_string()))?;
    // Mailboxes keep bundles for a week; sharing again keeps it a week more.
    let stored: Stored = reqwest::Client::new()
        .get(format!(
            "{}/blobs/{bundle_hash}/stored",
            mailbox_url.trim_end_matches('/')
        ))
        .send()
        .await
        .map_err(mailbox_error)?
        .error_for_status()
        .map_err(mailbox_error)?
        .json()
        .await
        .map_err(mailbox_error)?;
    if !stored.stored {
        return Err(SharingError::Expired);
    }
    let health: Health = reqwest::Client::new()
        .get(format!("{}/health", mailbox_url.trim_end_matches('/')))
        .send()
        .await
        .map_err(mailbox_error)?
        .error_for_status()
        .map_err(mailbox_error)?
        .json()
        .await
        .map_err(mailbox_error)?;
    let mailbox_id = health.endpoint_addr.id;

    let addresses = MemoryLookup::new();
    addresses.add_endpoint_info(health.endpoint_addr);
    let endpoint = Endpoint::builder(presets::N0)
        .address_lookup(addresses)
        .bind()
        .await
        .map_err(download_error)?;
    let store = MemStore::new();
    // The mailbox serves blobs under a protocol id mixed with its network id,
    // as p2panda mixes them.
    let alpn = blake3::hash(&[iroh_blobs::ALPN, &bundles_network_id()].concat());
    let downloader = Downloader::builder(&store, &endpoint)
        .alpn(alpn.as_bytes().to_vec())
        .build();
    let fetched = tokio::time::timeout(
        DOWNLOAD_TIMEOUT,
        downloader.download(hash, vec![mailbox_id]),
    )
    .await;
    let bundle = match fetched {
        Err(_) => Err(download_error("it took too long")),
        Ok(Err(error)) => Err(download_error(error)),
        Ok(Ok(())) => store
            .get_bytes(hash)
            .await
            .map(|bytes| bytes.to_vec())
            .map_err(download_error),
    };
    endpoint.close().await;
    let bundle = bundle?;
    if bundle.len() as u64 > MAX_BUNDLE_BYTES || Hash::new(&bundle) != hash {
        return Err(SharingError::WrongBundle);
    }
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "e8adcfc95a2bcb2f235b3d3d772c670623ff46f976627179022ff3968bd60f65";

    #[test]
    fn a_link_carries_the_bundle_hash() {
        assert_eq!(bundle_hash_in(&link(HASH)).unwrap(), HASH);
        assert_eq!(
            bundle_hash_in(&format!("einesdebutxaca://tool/{HASH}")).unwrap(),
            HASH
        );
        assert_eq!(bundle_hash_in(&format!(" {}/ ", link(HASH))).unwrap(), HASH);
    }

    #[test]
    fn other_links_are_refused() {
        for other in [
            format!("https://example.com/t/{HASH}"),
            "https://einesdebutxaca.cat/t/not-a-hash".to_string(),
            "einesdebutxaca://tool/".to_string(),
            "hola".to_string(),
        ] {
            assert!(bundle_hash_in(&other).is_err(), "{other}");
        }
    }

    /// Needs a mailbox server started with `--network-id` set to
    /// `bundles_network_id()` in hex, at MAILBOX_URL.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs a mailbox server at MAILBOX_URL"]
    async fn a_bundle_left_on_a_mailbox_comes_back_the_same() {
        let url = std::env::var("MAILBOX_URL").expect("MAILBOX_URL is set");
        let bundle = b"not really a zip, but bytes all the same".repeat(1000);
        let hash = upload(&url, bundle.clone()).await.unwrap();
        assert_eq!(download(&url, &hash).await.unwrap(), bundle);
        let never_left = Hash::new(b"never left on the mailbox").to_hex().to_string();
        assert!(matches!(
            download(&url, &never_left).await,
            Err(SharingError::Expired)
        ));
    }

    #[test]
    fn prints_the_bundles_network_id_for_the_mailbox_server() {
        let hex: String = bundles_network_id()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        println!("bundles network id: {hex}");
    }
}

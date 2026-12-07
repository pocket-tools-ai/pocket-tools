//! Getting a tool from a link. A link names the tool by its hash, fetched
//! from the tool repository server (`einesdebutxaca://install?tool=<hash>`), or
//! points to its zip anywhere on the web (`?url=<zip>`); the same works on the
//! website for phones without the app yet.

use std::time::Duration;

use reqwest::Url;

const LINK_DOMAIN: &str = "einesdebutxaca.cat";
const INSTALL_PATH: &str = "install";
/// What a tool's zip may weigh.
pub const MAX_ZIP_BYTES: u64 = 16 * 1024 * 1024;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(thiserror::Error, Debug)]
pub enum LinkError {
    #[error("{0} is not a link to a tool")]
    NotALink(String),
    #[error("the tool could not be fetched: {0}")]
    Download(String),
    #[error("the tool is larger than {MAX_ZIP_BYTES} bytes")]
    TooLarge,
}

/// What a link points to.
#[derive(Debug, PartialEq, Eq)]
pub enum Link {
    /// A tool the tool repository server keeps, by the hash of its zip.
    Tool(String),
    Zip(Url),
}

/// The link that shares a kept tool.
pub fn share_link(hash: &str) -> String {
    format!("https://{LINK_DOMAIN}/{INSTALL_PATH}?tool={hash}")
}

/// What either form of link points to.
pub fn link_in(link: &str) -> Result<Link, LinkError> {
    let not_a_link = || LinkError::NotALink(link.to_string());
    let parsed = Url::parse(link.trim()).map_err(|_| not_a_link())?;
    let is_install = match parsed.scheme() {
        "einesdebutxaca" => parsed.host_str() == Some(INSTALL_PATH),
        "https" => {
            parsed.host_str() == Some(LINK_DOMAIN)
                && parsed.path().trim_matches('/') == INSTALL_PATH
        }
        _ => false,
    };
    if !is_install {
        return Err(not_a_link());
    }
    if let Some((_, hash)) = parsed.query_pairs().find(|(name, _)| name == "tool") {
        let is_hash = hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit());
        if !is_hash {
            return Err(not_a_link());
        }
        return Ok(Link::Tool(hash.to_ascii_lowercase()));
    }
    let url = parsed
        .query_pairs()
        .find(|(name, _)| name == "url")
        .and_then(|(_, url)| Url::parse(&url).ok())
        .ok_or_else(not_a_link)?;
    // Plain http only for this device, which is where tests serve tools from.
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
    if url.scheme() != "https" && !(url.scheme() == "http" && local) {
        return Err(not_a_link());
    }
    Ok(Link::Zip(url))
}

/// Downloads the zip, stopping past what a tool may weigh.
pub async fn download(url: Url) -> Result<Vec<u8>, LinkError> {
    let failed = |error: reqwest::Error| LinkError::Download(error.to_string());
    let mut response = reqwest::Client::new()
        .get(url)
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .await
        .map_err(failed)?
        .error_for_status()
        .map_err(failed)?;
    let mut zip = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        zip.extend_from_slice(&chunk);
        if zip.len() as u64 > MAX_ZIP_BYTES {
            return Err(LinkError::TooLarge);
        }
    }
    Ok(zip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_carries_where_the_zip_is() {
        let zip = Url::parse("https://files.catbox.moe/abc123.zip").unwrap();
        let encoded = "https%3A%2F%2Ffiles.catbox.moe%2Fabc123.zip";
        for link in [
            format!("einesdebutxaca://install?url={encoded}"),
            format!("https://einesdebutxaca.cat/install?url={encoded}"),
            format!(" https://einesdebutxaca.cat/install/?url={encoded} "),
        ] {
            assert_eq!(link_in(&link).unwrap(), Link::Zip(zip.clone()), "{link}");
        }
    }

    #[test]
    fn a_link_can_name_a_kept_tool_by_its_hash() {
        let hash = "ab".repeat(32);
        assert_eq!(
            link_in(&share_link(&hash)).unwrap(),
            Link::Tool(hash.clone())
        );
        assert_eq!(
            link_in(&format!("einesdebutxaca://install?tool={hash}")).unwrap(),
            Link::Tool(hash)
        );
        assert!(link_in("einesdebutxaca://install?tool=not-a-hash").is_err());
    }

    #[test]
    fn zips_are_only_fetched_over_https() {
        for refused in [
            "einesdebutxaca://install?url=http%3A%2F%2Fexample.com%2Ft.zip",
            "einesdebutxaca://install?url=file%3A%2F%2F%2Fetc%2Fpasswd",
            "einesdebutxaca://install",
            "https://example.com/install?url=https%3A%2F%2Fexample.com%2Ft.zip",
            "hola",
        ] {
            assert!(link_in(refused).is_err(), "{refused}");
        }
        assert!(
            link_in("einesdebutxaca://install?url=http%3A%2F%2F127.0.0.1%3A8000%2Ft.zip").is_ok()
        );
    }
}

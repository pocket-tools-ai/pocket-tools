//! Getting a tool from a link. A link points to the tool's zip anywhere on
//! the web: `einesdebutxaca://install?url=<zip>`, or the same on the website
//! for phones without the app yet.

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

/// Where the tool's zip is, read out of either form of link.
pub fn zip_url_in(link: &str) -> Result<Url, LinkError> {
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
    Ok(url)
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
            assert_eq!(zip_url_in(&link).unwrap(), zip, "{link}");
        }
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
            assert!(zip_url_in(refused).is_err(), "{refused}");
        }
        assert!(
            zip_url_in("einesdebutxaca://install?url=http%3A%2F%2F127.0.0.1%3A8000%2Ft.zip")
                .is_ok()
        );
    }
}

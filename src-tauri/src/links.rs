//! Getting a tool from a link. A link names the tool by the hash of its
//! bundle, which the mailbox keeps (`einesdebutxaca://install?tool=<hash>`);
//! the same works on the website for phones without the app yet.

use reqwest::Url;
use tool::BundleHash;

const LINK_DOMAIN: &str = "einesdebutxaca.cat";
const INSTALL_PATH: &str = "install";
/// What a `.tool` file may weigh.
pub const MAX_ZIP_BYTES: u64 = 16 * 1024 * 1024;

#[derive(thiserror::Error, Debug)]
#[error("{0} is not a link to a tool")]
pub struct NotALink(String);

/// The link that shares a kept tool.
pub fn share_link(hash: &BundleHash) -> String {
    format!("https://{LINK_DOMAIN}/{INSTALL_PATH}?tool={hash}")
}

/// The bundle the link names.
pub fn hash_in(link: &str) -> Result<BundleHash, NotALink> {
    let not_a_link = || NotALink(link.to_string());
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
    let hash = parsed
        .query_pairs()
        .find(|(name, _)| name == "tool")
        .map(|(_, hash)| hash)
        .ok_or_else(not_a_link)?;
    // Typed out by hand, a link may come in capitals.
    hash.to_ascii_lowercase().parse().map_err(|_| not_a_link())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_a_kept_tool_by_its_hash() {
        let hash: BundleHash = "ab".repeat(32).parse().unwrap();
        for link in [
            share_link(&hash),
            format!("einesdebutxaca://install?tool={hash}"),
            format!(
                " https://einesdebutxaca.cat/install/?tool={} ",
                hash.to_string().to_uppercase()
            ),
        ] {
            assert_eq!(hash_in(&link).unwrap(), hash, "{link}");
        }
    }

    #[test]
    fn anything_else_is_not_a_link() {
        for refused in [
            "einesdebutxaca://install?tool=not-a-hash".to_string(),
            "einesdebutxaca://install?url=https%3A%2F%2Fexample.com%2Ft.zip".to_string(),
            "einesdebutxaca://install".to_string(),
            format!("https://example.com/install?tool={}", "ab".repeat(32)),
            "hola".to_string(),
        ] {
            assert!(hash_in(&refused).is_err(), "{refused}");
        }
    }
}

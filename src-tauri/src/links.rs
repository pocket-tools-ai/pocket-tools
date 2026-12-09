//! Getting a tool from a link. A link names the tool by its key,
//! `<owner>.<nonce>`, which names its topic, where its versions are
//! published (`einesdebutxaca://install?tool=<key>`); the same works on the
//! website for phones without the app yet.

use reqwest::Url;
use tool_registry::ToolKey;

const LINK_DOMAIN: &str = "einesdebutxaca.cat";
const INSTALL_PATH: &str = "install";
/// What a tool's zip may weigh.
pub const MAX_ZIP_BYTES: u64 = 16 * 1024 * 1024;

#[derive(thiserror::Error, Debug)]
#[error("{0} is not a link to a tool")]
pub struct NotALink(String);

/// The link that installs the tool.
pub fn share_link(key: &ToolKey) -> String {
    format!("https://{LINK_DOMAIN}/{INSTALL_PATH}?tool={key}")
}

/// The key of the tool the link names.
pub fn key_in(link: &str) -> Result<ToolKey, NotALink> {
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
    parsed
        .query_pairs()
        .find(|(name, _)| name == "tool")
        .map(|(_, key)| key.to_ascii_lowercase())
        .ok_or_else(not_a_link)?
        .parse()
        .map_err(|_| not_a_link())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_a_tool_by_its_key() {
        let key = ToolKey::generate(&"ab".repeat(32));
        for link in [
            share_link(&key),
            format!("einesdebutxaca://install?tool={key}"),
            format!(
                " https://einesdebutxaca.cat/install/?tool={} ",
                key.to_string().to_uppercase()
            ),
        ] {
            assert_eq!(key_in(&link).unwrap(), key, "{link}");
        }
    }

    #[test]
    fn anything_else_is_not_a_link() {
        let key = ToolKey::generate(&"ab".repeat(32));
        for refused in [
            "einesdebutxaca://install?tool=not-a-key".to_string(),
            // Links that named a zip by its hash no longer install anything.
            format!("einesdebutxaca://install?tool={}", "ab".repeat(32)),
            "einesdebutxaca://install?url=https%3A%2F%2Fexample.com%2Ft.zip".to_string(),
            "einesdebutxaca://install".to_string(),
            format!("https://example.com/install?tool={key}"),
            "hola".to_string(),
        ] {
            assert!(key_in(&refused).is_err(), "{refused}");
        }
    }
}

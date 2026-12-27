//! `https://tool.pockettools.ai/<bundle>#/item/abc/` names the bundle by its hash in
//! base64url and, after the `#`, which a browser never sends, where in the tool it points. Shared
//! in Catalan, the link is at `eina.einesdebutxaca.cat`, which leads to the same viewer.
//! `einesdebutxaca://install?tool=<bundle>&route=<route>` names the same. `VIEWER_URL` has links
//! point at another viewer; links to any of them are read.

use reqwest::Url;
use tool::BundleHash;

use crate::notifications::change_requests::Language;

pub const PUBLIC_VIEWER: &str = "https://tool.pockettools.ai";
pub const CATALAN_VIEWER: &str = "https://eina.einesdebutxaca.cat";
const INSTALL: &str = "install";
pub const MAX_ZIP_BYTES: u64 = 16 * 1024 * 1024;

#[derive(thiserror::Error, Debug)]
#[error("{0} is not a link to a tool")]
pub struct NotAToolLink(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolLink {
    pub bundle: BundleHash,
    /// `/item/abc/`, with its query if it has one.
    pub route: Option<String>,
}

/// `None` for the tool's start.
pub fn normalize_route(given: &str) -> Option<String> {
    let given = given.trim();
    let route = if given.starts_with('/') {
        given.to_string()
    } else {
        format!("/{given}")
    };
    (route != "/").then_some(route)
}

pub fn share_link(bundle: &BundleHash, route: Option<&str>, language: Language) -> String {
    share_link_at(&crate::viewer_url(language), bundle, route)
}

fn share_link_at(viewer: &Url, bundle: &BundleHash, route: Option<&str>) -> String {
    let mut link = viewer
        .join(&bundle.link_name())
        .expect("base64url is a path");
    link.set_fragment(route.and_then(normalize_route).as_deref());
    link.to_string()
}

pub fn parse_tool_link(link: &str) -> Result<ToolLink, NotAToolLink> {
    parse_tool_link_of_viewer(crate::configured_viewer_url().as_ref(), link)
}

fn parse_tool_link_of_viewer(
    configured_viewer: Option<&Url>,
    link: &str,
) -> Result<ToolLink, NotAToolLink> {
    let not_a_link = || NotAToolLink(link.to_string());
    let public_viewers = [PUBLIC_VIEWER, CATALAN_VIEWER].map(|url| Url::parse(url).expect("a URL"));
    let at_a_viewer = |parsed: &Url| {
        configured_viewer
            .into_iter()
            .chain(&public_viewers)
            .any(|viewer| parsed.origin() == viewer.origin())
    };
    let parsed = Url::parse(link.trim()).map_err(|_| not_a_link())?;
    let (hash, route) = match parsed.scheme() {
        "einesdebutxaca" if parsed.host_str() == Some(INSTALL) => {
            let named = |name: &str| {
                parsed
                    .query_pairs()
                    .find(|(given, _)| given == name)
                    .map(|(_, value)| value.into_owned())
            };
            (named("tool").ok_or_else(not_a_link)?, named("route"))
        }
        _ if at_a_viewer(&parsed) => {
            // Maybe typed with a slash after it.
            let hash = parsed.path().trim_matches('/').to_string();
            (hash, parsed.fragment().map(str::to_string))
        }
        _ => return Err(not_a_link()),
    };
    let bundle = BundleHash::from_link_name(&hash).ok_or_else(not_a_link)?;
    Ok(ToolLink {
        bundle,
        route: route.as_deref().and_then(normalize_route),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash() -> BundleHash {
        "ab".repeat(32).parse().unwrap()
    }

    #[test]
    fn a_link_names_a_kept_tool_by_its_hash() {
        let hash = hash();
        let name = hash.link_name();
        let at_the_start = ToolLink {
            bundle: hash,
            route: None,
        };
        for link in [
            share_link(&hash, None, Language::English),
            share_link(&hash, Some("/"), Language::Catalan),
            format!("einesdebutxaca://install?tool={name}"),
            format!(" https://tool.pockettools.ai/{name}/ "),
            format!("https://eina.einesdebutxaca.cat/{name}#/"),
        ] {
            assert_eq!(parse_tool_link(&link).unwrap(), at_the_start, "{link}");
        }
    }

    #[test]
    fn a_link_points_where_in_the_tool_it_was_shared() {
        let hash = hash();
        let name = hash.link_name();
        let link = share_link(&hash, Some("/item/abc/"), Language::English);
        assert_eq!(
            link,
            format!("https://tool.pockettools.ai/{name}#/item/abc/")
        );
        let at_the_item = ToolLink {
            bundle: hash,
            route: Some("/item/abc/".to_string()),
        };
        assert_eq!(parse_tool_link(&link).unwrap(), at_the_item);
        let custom = format!("einesdebutxaca://install?tool={name}&route=%2Fitem%2Fabc%2F");
        assert_eq!(parse_tool_link(&custom).unwrap(), at_the_item);

        let with_query = share_link(&hash, Some("/search/?q=pa amb tomàquet"), Language::Catalan);
        let found = parse_tool_link(&with_query).unwrap();
        assert_eq!(
            found.route.as_deref(),
            Some("/search/?q=pa%20amb%20tom%C3%A0quet")
        );
    }

    #[test]
    fn a_link_shared_in_catalan_is_at_the_catalan_address() {
        let hash = hash();
        let name = hash.link_name();
        assert_eq!(
            share_link(&hash, Some("/item/abc/"), Language::Catalan),
            format!("https://eina.einesdebutxaca.cat/{name}#/item/abc/")
        );
    }

    #[test]
    fn a_link_points_at_the_viewer_named_and_any_is_read() {
        let hash = hash();
        let name = hash.link_name();
        let local: Url = "http://127.0.0.1:3000".parse().unwrap();
        let link = share_link_at(&local, &hash, Some("/item/abc/"));
        assert_eq!(link, format!("http://127.0.0.1:3000/{name}#/item/abc/"));
        let at_the_item = ToolLink {
            bundle: hash,
            route: Some("/item/abc/".to_string()),
        };
        for link in [
            link,
            format!("https://tool.pockettools.ai/{name}#/item/abc/"),
            format!("https://eina.einesdebutxaca.cat/{name}#/item/abc/"),
        ] {
            assert_eq!(
                parse_tool_link_of_viewer(Some(&local), &link).unwrap(),
                at_the_item,
                "{link}"
            );
        }
        let elsewhere = format!("http://127.0.0.1:3001/{name}#/item/abc/");
        assert!(parse_tool_link_of_viewer(Some(&local), &elsewhere).is_err());
    }

    #[test]
    fn anything_else_is_not_a_link() {
        let name = hash().link_name();
        for refused in [
            "einesdebutxaca://install?tool=not-a-hash".to_string(),
            "einesdebutxaca://install?url=https%3A%2F%2Fexample.com%2Ft.zip".to_string(),
            "einesdebutxaca://install".to_string(),
            format!("https://example.com/{name}"),
            format!("https://eina.einesdebutxaca.cat/{}", "ab".repeat(32)),
            "https://tool.pockettools.ai/".to_string(),
            "https://eina.einesdebutxaca.cat/hola/item/".to_string(),
            format!("https://eina.einesdebutxaca.cat/{name}/item/abc/"),
            "hola".to_string(),
        ] {
            assert!(parse_tool_link(&refused).is_err(), "{refused}");
        }
    }
}

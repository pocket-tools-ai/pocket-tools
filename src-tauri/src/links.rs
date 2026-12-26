//! Getting a tool from a link. A link names the tool by the hash of its
//! bundle, which the relay keeps, in base64url, and after a `#`, if it
//! points inside the tool, where:
//! `https://eina.einesdebutxaca.cat/<bundle>#/item/abc/`. With
//! the app installed the phone opens the link here; without it, the
//! browser shows the tool from the tool viewer (`crates/tool-viewer`), only
//! to look at, and never sends it the route. `VIEWER_URL` names another
//! viewer, such as the one `just dev` runs: links then point at it, and
//! links to either are read.
//! `einesdebutxaca://install?tool=<bundle>&route=<route>` names the same.

use reqwest::Url;
use tool::BundleHash;

pub const PUBLIC_VIEWER: &str = "https://eina.einesdebutxaca.cat";
const INSTALL: &str = "install";
/// What a `.tool` file may weigh.
pub const MAX_ZIP_BYTES: u64 = 16 * 1024 * 1024;

#[derive(thiserror::Error, Debug)]
#[error("{0} is not a link to a tool")]
pub struct NotAToolLink(String);

/// What a link names: the tool's bundle, and where inside the tool it
/// points, if anywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolLink {
    pub bundle: BundleHash,
    /// Where inside the tool, as the tool said it, with its query if it has
    /// one: `/item/abc/`.
    pub route: Option<String>,
}

/// A route the tool gave, as a link carries it: starting with `/`, and
/// none for the tool's start.
pub fn normalize_route(given: &str) -> Option<String> {
    let given = given.trim();
    let route = if given.starts_with('/') {
        given.to_string()
    } else {
        format!("/{given}")
    };
    (route != "/").then_some(route)
}

/// The link that shares a kept tool, at `route` inside it if given.
pub fn share_link(bundle: &BundleHash, route: Option<&str>) -> String {
    share_link_at(&crate::viewer_url(), bundle, route)
}

fn share_link_at(viewer: &Url, bundle: &BundleHash, route: Option<&str>) -> String {
    let mut link = viewer
        .join(&bundle.link_name())
        .expect("base64url is a path");
    link.set_fragment(route.and_then(normalize_route).as_deref());
    link.to_string()
}

/// The bundle the link names, and where inside the tool it points.
pub fn parse_tool_link(link: &str) -> Result<ToolLink, NotAToolLink> {
    parse_tool_link_of_viewer(&crate::viewer_url(), link)
}

fn parse_tool_link_of_viewer(viewer: &Url, link: &str) -> Result<ToolLink, NotAToolLink> {
    let not_a_link = || NotAToolLink(link.to_string());
    let public_viewer = Url::parse(PUBLIC_VIEWER).expect("a URL");
    let at_a_viewer = |parsed: &Url| {
        parsed.origin() == viewer.origin() || parsed.origin() == public_viewer.origin()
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
            // The path is the bundle alone, maybe typed with a slash after it.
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
            share_link(&hash, None),
            share_link(&hash, Some("/")),
            format!("einesdebutxaca://install?tool={name}"),
            // Pasted with spaces, or with a slash after it.
            format!(" https://eina.einesdebutxaca.cat/{name}/ "),
            format!("https://eina.einesdebutxaca.cat/{name}#/"),
        ] {
            assert_eq!(parse_tool_link(&link).unwrap(), at_the_start, "{link}");
        }
    }

    #[test]
    fn a_link_points_where_in_the_tool_it_was_shared() {
        let hash = hash();
        let name = hash.link_name();
        let link = share_link(&hash, Some("/item/abc/"));
        assert_eq!(
            link,
            format!("https://eina.einesdebutxaca.cat/{name}#/item/abc/")
        );
        let at_the_item = ToolLink {
            bundle: hash,
            route: Some("/item/abc/".to_string()),
        };
        assert_eq!(parse_tool_link(&link).unwrap(), at_the_item);
        let custom = format!("einesdebutxaca://install?tool={name}&route=%2Fitem%2Fabc%2F");
        assert_eq!(parse_tool_link(&custom).unwrap(), at_the_item);

        let with_query = share_link(&hash, Some("/search/?q=pa amb tomàquet"));
        let found = parse_tool_link(&with_query).unwrap();
        assert_eq!(
            found.route.as_deref(),
            Some("/search/?q=pa%20amb%20tom%C3%A0quet")
        );
    }

    #[test]
    fn a_link_points_at_the_viewer_named_and_either_is_read() {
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
            format!("https://eina.einesdebutxaca.cat/{name}#/item/abc/"),
        ] {
            assert_eq!(
                parse_tool_link_of_viewer(&local, &link).unwrap(),
                at_the_item,
                "{link}"
            );
        }
        let elsewhere = format!("http://127.0.0.1:3001/{name}#/item/abc/");
        assert!(parse_tool_link_of_viewer(&local, &elsewhere).is_err());
    }

    #[test]
    fn anything_else_is_not_a_link() {
        let name = hash().link_name();
        for refused in [
            "einesdebutxaca://install?tool=not-a-hash".to_string(),
            "einesdebutxaca://install?url=https%3A%2F%2Fexample.com%2Ft.zip".to_string(),
            "einesdebutxaca://install".to_string(),
            format!("https://example.com/{name}"),
            // A hash in hex, as links once named it.
            format!("https://eina.einesdebutxaca.cat/{}", "ab".repeat(32)),
            "https://eina.einesdebutxaca.cat/".to_string(),
            "https://eina.einesdebutxaca.cat/hola/item/".to_string(),
            // The route goes after a `#`, never in the path.
            format!("https://eina.einesdebutxaca.cat/{name}/item/abc/"),
            "hola".to_string(),
        ] {
            assert!(parse_tool_link(&refused).is_err(), "{refused}");
        }
    }
}

//! Getting a tool from a link. A link names the tool by the hash of its
//! bundle, which the relay keeps, and then, if it points inside the tool,
//! where: `https://eina.einesdebutxaca.cat/<hash>/item/abc/`. With the app
//! installed the phone opens the link here; without it, the browser shows
//! the tool from the tool viewer (`crates/tool-viewer`), only to look at.
//! `einesdebutxaca://install?tool=<hash>&route=<route>` names the same.

use reqwest::Url;
use tool::BundleHash;

const LINK_DOMAIN: &str = "eina.einesdebutxaca.cat";
const INSTALL: &str = "install";
/// What a `.tool` file may weigh.
pub const MAX_ZIP_BYTES: u64 = 16 * 1024 * 1024;

#[derive(thiserror::Error, Debug)]
#[error("{0} is not a link to a tool")]
pub struct NotALink(String);

/// What a link names: the tool's bundle, and where inside the tool it
/// points, if anywhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub bundle: BundleHash,
    /// A path inside the tool, with its query if it has one: `/item/abc/`.
    pub route: Option<String>,
}

/// A route the tool gave, as a link carries it: starting with `/`, and
/// none for the tool's start.
fn route_of(given: &str) -> Option<String> {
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
    let mut link = Url::parse(&format!("https://{LINK_DOMAIN}/{bundle}"))
        .expect("the domain and a hash make a URL");
    if let Some(route) = route.and_then(route_of) {
        let (path, query) = match route.split_once('?') {
            Some((path, query)) => (path.to_string(), Some(query.to_string())),
            None => (route, None),
        };
        link.set_path(&format!("/{bundle}{path}"));
        link.set_query(query.as_deref());
    }
    link.to_string()
}

/// The bundle the link names, and where inside the tool it points.
pub fn link_in(link: &str) -> Result<Link, NotALink> {
    let not_a_link = || NotALink(link.to_string());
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
        "https" if parsed.host_str() == Some(LINK_DOMAIN) => {
            let path = parsed.path().trim_start_matches('/');
            let (hash, rest) = path.split_once('/').unwrap_or((path, ""));
            let route = match parsed.query() {
                Some(query) => format!("/{rest}?{query}"),
                None => format!("/{rest}"),
            };
            (hash.to_string(), Some(route))
        }
        _ => return Err(not_a_link()),
    };
    // Typed out by hand, a link may come in capitals.
    let bundle = hash
        .to_ascii_lowercase()
        .parse()
        .map_err(|_| not_a_link())?;
    Ok(Link {
        bundle,
        route: route.as_deref().and_then(route_of),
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
        let at_the_start = Link {
            bundle: hash,
            route: None,
        };
        for link in [
            share_link(&hash, None),
            share_link(&hash, Some("/")),
            format!("einesdebutxaca://install?tool={hash}"),
            format!(
                " https://eina.einesdebutxaca.cat/{}/ ",
                hash.to_string().to_uppercase()
            ),
        ] {
            assert_eq!(link_in(&link).unwrap(), at_the_start, "{link}");
        }
    }

    #[test]
    fn a_link_points_where_in_the_tool_it_was_shared() {
        let hash = hash();
        let link = share_link(&hash, Some("/item/abc/"));
        assert_eq!(
            link,
            format!("https://eina.einesdebutxaca.cat/{hash}/item/abc/")
        );
        let at_the_item = Link {
            bundle: hash,
            route: Some("/item/abc/".to_string()),
        };
        assert_eq!(link_in(&link).unwrap(), at_the_item);
        let custom = format!("einesdebutxaca://install?tool={hash}&route=%2Fitem%2Fabc%2F");
        assert_eq!(link_in(&custom).unwrap(), at_the_item);

        let with_query = share_link(&hash, Some("/search/?q=pa amb tomàquet"));
        let found = link_in(&with_query).unwrap();
        assert_eq!(
            found.route.as_deref(),
            Some("/search/?q=pa%20amb%20tom%C3%A0quet")
        );
    }

    #[test]
    fn anything_else_is_not_a_link() {
        for refused in [
            "einesdebutxaca://install?tool=not-a-hash".to_string(),
            "einesdebutxaca://install?url=https%3A%2F%2Fexample.com%2Ft.zip".to_string(),
            "einesdebutxaca://install".to_string(),
            format!("https://example.com/{}", "ab".repeat(32)),
            "https://eina.einesdebutxaca.cat/".to_string(),
            "https://eina.einesdebutxaca.cat/hola/item/".to_string(),
            "hola".to_string(),
        ] {
            assert!(link_in(&refused).is_err(), "{refused}");
        }
    }
}

//! `https://tool.pockettools.ai/<code>#/item/abc/` invites to a tool with its invite code in
//! base64url and says, after the `#`, which a browser never sends, where in the tool it points. Made
//! in Catalan, the link is at `eina.einesdebutxaca.cat`, which leads to the same viewer.
//! `einesdebutxaca://install?invite=<code>&route=<route>` says the same. `VIEWER_URL` has links
//! point at another viewer; links to any of them are read.
//!
//! The viewer's link to the Play Store carries `invite=<code>&route=<route>` as its referrer, for
//! the app to know what tool it was installed for (`tauri-plugin-install-referrer`).

use reqwest::Url;
use tool::InviteCode;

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
    pub invite_code: InviteCode,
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

pub fn invite_link(code: &InviteCode, route: Option<&str>, language: Language) -> String {
    invite_link_at(&crate::viewer_url(language), code, route)
}

fn invite_link_at(viewer: &Url, code: &InviteCode, route: Option<&str>) -> String {
    let mut link = viewer.join(&code.link_name()).expect("base64url is a path");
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
    let (code, route) = match parsed.scheme() {
        "einesdebutxaca" if parsed.host_str() == Some(INSTALL) => {
            let named = |name: &str| {
                parsed
                    .query_pairs()
                    .find(|(given, _)| given == name)
                    .map(|(_, value)| value.into_owned())
            };
            (named("invite").ok_or_else(not_a_link)?, named("route"))
        }
        _ if at_a_viewer(&parsed) => {
            // Maybe typed with a slash after it.
            let code = parsed.path().trim_matches('/').to_string();
            (code, parsed.fragment().map(str::to_string))
        }
        _ => return Err(not_a_link()),
    };
    let invite_code = InviteCode::from_link_name(&code).ok_or_else(not_a_link)?;
    Ok(ToolLink {
        invite_code,
        route: route.as_deref().and_then(normalize_route),
    })
}

/// A phone shares it after the name of what it leads to.
pub fn tool_link_in_text(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|word| parse_tool_link(word).is_ok())
        .map(str::to_string)
}

/// `None` where the app was installed for no tool: the store makes up a referrer then.
pub fn tool_link_in_referrer(referrer: &str) -> Option<Url> {
    // Whether the store hands it over still percent-encoded, it does not say.
    let decoded = Url::parse(&format!("referrer:?it={referrer}"))
        .ok()
        .and_then(|url| url.query_pairs().next().map(|(_, it)| it.into_owned()));
    [Some(referrer.to_string()), decoded]
        .into_iter()
        .flatten()
        .map(|query| format!("einesdebutxaca://{INSTALL}?{query}"))
        .find(|link| parse_tool_link(link).is_ok())
        .and_then(|link| Url::parse(&link).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code() -> InviteCode {
        "ab".repeat(16).parse().unwrap()
    }

    #[test]
    fn a_link_invites_to_a_tool_by_its_code() {
        let code = code();
        let name = code.link_name();
        let at_the_start = ToolLink {
            invite_code: code,
            route: None,
        };
        for link in [
            invite_link(&code, None, Language::English),
            invite_link(&code, Some("/"), Language::Catalan),
            format!("einesdebutxaca://install?invite={name}"),
            format!(" https://tool.pockettools.ai/{name}/ "),
            format!("https://eina.einesdebutxaca.cat/{name}#/"),
        ] {
            assert_eq!(parse_tool_link(&link).unwrap(), at_the_start, "{link}");
        }
    }

    #[test]
    fn a_link_points_where_in_the_tool_it_was_made() {
        let code = code();
        let name = code.link_name();
        let link = invite_link(&code, Some("/item/abc/"), Language::English);
        assert_eq!(
            link,
            format!("https://tool.pockettools.ai/{name}#/item/abc/")
        );
        let at_the_item = ToolLink {
            invite_code: code,
            route: Some("/item/abc/".to_string()),
        };
        assert_eq!(parse_tool_link(&link).unwrap(), at_the_item);
        let custom = format!("einesdebutxaca://install?invite={name}&route=%2Fitem%2Fabc%2F");
        assert_eq!(parse_tool_link(&custom).unwrap(), at_the_item);

        let with_query = invite_link(&code, Some("/search/?q=pa amb tomàquet"), Language::Catalan);
        let found = parse_tool_link(&with_query).unwrap();
        assert_eq!(
            found.route.as_deref(),
            Some("/search/?q=pa%20amb%20tom%C3%A0quet")
        );
    }

    #[test]
    fn a_link_is_found_in_the_text_it_was_shared_with() {
        let link = invite_link(&code(), Some("/item/abc/"), Language::Catalan);
        assert_eq!(
            tool_link_in_text(&format!("Pa amb tomàquet\n{link}\n")),
            Some(link)
        );
        assert_eq!(tool_link_in_text("https://example.com/ and more"), None);
        assert_eq!(tool_link_in_text(""), None);
    }

    #[test]
    fn a_link_made_in_catalan_is_at_the_catalan_address() {
        let code = code();
        let name = code.link_name();
        assert_eq!(
            invite_link(&code, Some("/item/abc/"), Language::Catalan),
            format!("https://eina.einesdebutxaca.cat/{name}#/item/abc/")
        );
    }

    #[test]
    fn a_link_points_at_the_viewer_named_and_any_is_read() {
        let code = code();
        let name = code.link_name();
        let local: Url = "http://127.0.0.1:3000".parse().unwrap();
        let link = invite_link_at(&local, &code, Some("/item/abc/"));
        assert_eq!(link, format!("http://127.0.0.1:3000/{name}#/item/abc/"));
        let at_the_item = ToolLink {
            invite_code: code,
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
    fn a_referrer_names_the_tool_the_app_was_installed_for() {
        let code = code();
        let name = code.link_name();
        let named = |referrer: &str| {
            let link = tool_link_in_referrer(referrer)?;
            Some(parse_tool_link(link.as_str()).unwrap())
        };
        assert_eq!(
            named(&format!("invite={name}")),
            Some(ToolLink {
                invite_code: code,
                route: None
            })
        );
        let at_the_item = ToolLink {
            invite_code: code,
            route: Some("/item/pa & oli/".to_string()),
        };
        for referrer in [
            format!("invite={name}&route=%2Fitem%2Fpa+%26+oli%2F"),
            format!("invite%3D{name}%26route%3D%252Fitem%252Fpa%2B%2526%2Boli%252F"),
        ] {
            assert_eq!(named(&referrer), Some(at_the_item.clone()), "{referrer}");
        }
    }

    #[test]
    fn a_referrer_the_store_made_up_names_no_tool() {
        for referrer in [
            "",
            "utm_source=google-play&utm_medium=organic",
            "utm_source=(not%20set)&utm_medium=(not%20set)",
            "invite=not-a-code",
        ] {
            assert_eq!(tool_link_in_referrer(referrer), None, "{referrer}");
        }
    }

    #[test]
    fn anything_else_is_not_a_link() {
        let name = code().link_name();
        for refused in [
            "einesdebutxaca://install?invite=not-a-code".to_string(),
            "einesdebutxaca://install?url=https%3A%2F%2Fexample.com%2Ft.zip".to_string(),
            "einesdebutxaca://install".to_string(),
            format!("https://example.com/{name}"),
            format!("https://eina.einesdebutxaca.cat/{}", "ab".repeat(16)),
            "https://tool.pockettools.ai/".to_string(),
            "https://eina.einesdebutxaca.cat/hola/item/".to_string(),
            format!("https://eina.einesdebutxaca.cat/{name}/item/abc/"),
            "hola".to_string(),
        ] {
            assert!(parse_tool_link(&refused).is_err(), "{refused}");
        }
    }
}

use std::time::Duration;

use reqwest::Url;
use serde::Serialize;
use tool::{
    HttpRequestDomain,
    api::{Base64, HttpRequest},
};

use super::sending::{CheckedHttpRequest, HttpRequestSender, HttpResponse};

/// The person is already looking at the question it goes in.
const TIME_LIMIT: Duration = Duration::from_secs(10);
const MAX_ICON_BYTES: usize = 512 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HttpRequestDomainIcon {
    pub mime: String,
    pub bytes: Base64,
}

impl HttpRequestDomainIcon {
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, self.bytes)
    }
}

/// Asked of the domain itself, and of no service that would learn what each
/// person's tools connect to. None if it has none, or takes too long.
pub(super) async fn icon_of(
    sender: &HttpRequestSender,
    domain: &HttpRequestDomain,
) -> Option<HttpRequestDomainIcon> {
    let looking = async {
        let home = format!("https://{domain}/");
        if let Some(page) = get(sender, &home).await
            && let Some(url) = icon_named_in(&page)
            && let Some(icon) = icon_at(sender, &url).await
        {
            return Some(icon);
        }
        icon_at(sender, &format!("{home}favicon.ico")).await
    };
    tokio::time::timeout(TIME_LIMIT, looking).await.ok()?
}

async fn get(sender: &HttpRequestSender, url: &str) -> Option<HttpResponse> {
    let request = CheckedHttpRequest::check(HttpRequest {
        url: url.to_string(),
        method: "GET".to_string(),
        headers: Vec::new(),
        body: None,
    });
    // It carries nothing of the tool's, so it may be led anywhere.
    let response = sender.send(request.ok()?, |_| Ok(())).await.ok()?;
    (response.status == 200).then_some(response)
}

async fn icon_at(sender: &HttpRequestSender, url: &str) -> Option<HttpRequestDomainIcon> {
    let HttpResponse { body, .. } = get(sender, url).await?;
    let mime = mime_of_image(&body.0)?;
    (body.0.len() <= MAX_ICON_BYTES).then_some(HttpRequestDomainIcon { mime, bytes: body })
}

/// By what it is and not what the domain says: many answer a page to anything.
fn mime_of_image(bytes: &[u8]) -> Option<String> {
    if let Some(kind) = infer::get(bytes) {
        return (kind.matcher_type() == infer::MatcherType::Image)
            .then(|| kind.mime_type().to_string());
    }
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_lowercase();
    let is_svg = start.contains("<svg") && !start.contains("<html");
    is_svg.then(|| "image/svg+xml".to_string())
}

/// The one for a phone's home screen if there is one: the others may be tiny.
fn icon_named_in(page: &HttpResponse) -> Option<String> {
    let html = String::from_utf8_lossy(&page.body.0);
    // Each part is read once: whoever made the page could have made it to be
    // slow to read.
    let mut icons = html
        .split('<')
        .filter_map(|part| {
            let (tag, _) = part.split_once('>')?;
            let is_link = tag.get(..4)?.eq_ignore_ascii_case("link");
            let rel = is_link
                .then(|| attribute(tag, "rel"))??
                .to_ascii_lowercase();
            let is_icon = rel.split_whitespace().any(|word| {
                ["icon", "apple-touch-icon", "apple-touch-icon-precomposed"].contains(&word)
            });
            let href = is_icon.then(|| attribute(tag, "href"))??;
            Some((rel.contains("apple-touch-icon"), href.replace("&amp;", "&")))
        })
        .collect::<Vec<_>>();
    icons.sort_by_key(|(is_for_phones, _)| !is_for_phones);
    let (_, href) = icons.first()?;
    let url = Url::parse(&page.url).ok()?.join(href).ok()?;
    Some(url.to_string())
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lowercase = tag.to_ascii_lowercase();
    let value = lowercase.match_indices(name).find_map(|(at, _)| {
        let starts_a_word = lowercase[..at].ends_with(|c: char| c.is_ascii_whitespace());
        let rest = tag[at + name.len()..].trim_start().strip_prefix('=')?;
        starts_a_word.then(|| rest.trim_start())
    })?;
    match value.chars().next()? {
        quote @ ('"' | '\'') => value[1..].split(quote).next(),
        _ => value.split(|c: char| c.is_ascii_whitespace()).next(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named_in(html: &str) -> Option<String> {
        icon_named_in(&HttpResponse {
            url: "https://lrclib.net/home/".to_string(),
            status: 200,
            status_text: String::new(),
            headers: Vec::new(),
            body: Base64(html.as_bytes().to_vec()),
        })
    }

    #[test]
    fn a_page_names_its_icon_in_many_ways() {
        for (html, url) in [
            (
                r#"<link rel="icon" href="a.png">"#,
                "https://lrclib.net/home/a.png",
            ),
            (
                "<LINK HREF=/a.ico REL='shortcut icon'>",
                "https://lrclib.net/a.ico",
            ),
            (
                r#"Cançó<link rel=icon href=/a.ico><link rel="apple-touch-icon" href="//cdn.example.com/b?x=1&amp;y=2" />"#,
                "https://cdn.example.com/b?x=1&y=2",
            ),
        ] {
            assert_eq!(named_in(html).as_deref(), Some(url), "{html}");
        }
        for none in [
            "",
            "<link",
            r#"<link rel="stylesheet" href="icon.css">"#,
            "<link rel=icon>",
        ] {
            assert_eq!(named_in(none), None, "{none}");
        }
    }

    #[test]
    fn a_page_made_to_be_slow_to_read_is_not() {
        let links = "<link ".repeat(1_000_000);
        let started = std::time::Instant::now();
        assert_eq!(named_in(&format!("{links}>")), None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn only_an_image_is_an_icon() {
        assert_eq!(mime_of_image(b"\x89PNG\r\n\x1a\n").unwrap(), "image/png");
        assert_eq!(mime_of_image(b"<svg xmlns=''/>").unwrap(), "image/svg+xml");
        assert_eq!(mime_of_image(b"<!doctype html><html><svg>"), None);
        assert_eq!(mime_of_image(b"%PDF-1.7"), None);
    }
}

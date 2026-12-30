use std::{sync::Arc, time::Duration};

use encoding_rs::{Encoding, UTF_8};
use reqwest::{Client, Response, Url, header, redirect};
use serde::Serialize;
use tool::Site;

use super::public_addresses::PublicAddressesOnly;

const MAX_TEXT_BYTES: usize = 5 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const TIME_LIMIT: Duration = Duration::from_secs(30);
/// Where a page says its encoding, if its server doesn't.
const ENCODING_IS_SAID_WITHIN: usize = 1024;

/// Whatever its status: a site may say what went wrong in the text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FetchedText {
    /// Where it was at last, if the site sent the app elsewhere.
    pub url: String,
    pub status: u16,
    pub content_type: String,
    pub text: String,
}

pub(super) struct Address {
    pub site: Site,
    url: Url,
}

pub(super) fn parse_address(text: &str) -> Result<Address, String> {
    let url = Url::parse(text).map_err(|error| format!("\"{text}\" is not an address: {error}"))?;
    if url.scheme() != "https" {
        return Err("a tool reads only from addresses that begin with https://".to_string());
    }
    if url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return Err("the address must have no port, user or password".to_string());
    }
    let host = url.host_str().unwrap_or_default();
    let site: Site = host
        .parse()
        .map_err(|_| format!("\"{host}\" is not a site on the internet"))?;
    Ok(Address { site, url })
}

#[derive(Clone)]
pub(in crate::runtime) struct SiteFetcher {
    client: Client,
    /// Stands for every site.
    #[cfg(test)]
    pub(super) test_server: Option<std::net::SocketAddr>,
}

impl SiteFetcher {
    pub fn new() -> Self {
        // No cookies: a site never knows the person from one time to the next.
        let client = Client::builder()
            // The system's certificates are out of OpenSSL's reach on Android.
            .use_rustls_tls()
            .https_only(!cfg!(test))
            .dns_resolver(Arc::new(PublicAddressesOnly))
            // Each is looked at first: it may lead to a site the tool can't read.
            .redirect(redirect::Policy::none())
            .referer(false)
            .timeout(TIME_LIMIT)
            .user_agent("PocketTools (https://pockettools.ai)")
            .build()
            .expect("plain settings");
        SiteFetcher {
            client,
            #[cfg(test)]
            test_server: None,
        }
    }

    pub(super) async fn fetch_text(
        &self,
        mut address: Address,
        let_sites: &[Site],
    ) -> Result<FetchedText, String> {
        for _ in 0..=MAX_REDIRECTS {
            let answered = self.get(&address).await?;
            let Some(elsewhere) = redirected_to(&address.url, &answered) else {
                return read_text(&address, answered).await;
            };
            address = parse_address(&elsewhere)?;
            if !let_sites.contains(&address.site) {
                return Err(format!(
                    "it leads to {}, which the tool may not read from: list it in manifest.json too",
                    address.site
                ));
            }
        }
        Err("it leads from one address to another without end".to_string())
    }

    async fn get(&self, address: &Address) -> Result<Response, String> {
        let asking = self.client.get(self.address_asked(address));
        #[cfg(test)]
        let asking = asking.header("x-site", address.site.to_string());
        asking
            .send()
            .await
            .map_err(|error| not_reached(&address.site, error))
    }

    #[cfg(not(test))]
    fn address_asked(&self, address: &Address) -> Url {
        address.url.clone()
    }

    #[cfg(test)]
    fn address_asked(&self, address: &Address) -> Url {
        let mut url = address.url.clone();
        if let Some(server) = self.test_server {
            url.set_scheme("http").unwrap();
            url.set_ip_host(server.ip()).unwrap();
            url.set_port(Some(server.port())).unwrap();
        }
        url
    }
}

fn not_reached(site: &Site, error: reqwest::Error) -> String {
    if error.is_timeout() {
        return format!("{site} took too long to answer");
    }
    format!("{site} can't be reached now: {}", error.without_url())
}

fn redirected_to(from: &Url, answered: &Response) -> Option<String> {
    if !answered.status().is_redirection() {
        return None;
    }
    let location = answered.headers().get(header::LOCATION)?.to_str().ok()?;
    Some(from.join(location).ok()?.to_string())
}

async fn read_text(address: &Address, mut answered: Response) -> Result<FetchedText, String> {
    let status = answered.status().as_u16();
    let content_type = answered
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|said| said.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let mut bytes = Vec::new();
    while let Some(chunk) = answered
        .chunk()
        .await
        .map_err(|error| not_reached(&address.site, error))?
    {
        if bytes.len() + chunk.len() > MAX_TEXT_BYTES {
            return Err("it weighs more than 5 MB".to_string());
        }
        bytes.extend_from_slice(&chunk);
    }
    // One at the start of the text wins, as in a browser.
    let (text, _, _) = encoding_of(&content_type, &bytes).decode(&bytes);
    Ok(FetchedText {
        url: address.url.to_string(),
        status,
        content_type,
        text: text.into_owned(),
    })
}

fn encoding_of(content_type: &str, bytes: &[u8]) -> &'static Encoding {
    let start = &bytes[..bytes.len().min(ENCODING_IS_SAID_WITHIN)];
    charset_said_in(content_type)
        .or_else(|| {
            content_type
                .contains("html")
                .then(|| charset_said_in(&String::from_utf8_lossy(start)))?
        })
        .unwrap_or(UTF_8)
}

fn charset_said_in(text: &str) -> Option<&'static Encoding> {
    let text = text.to_ascii_lowercase();
    let (_, said) = text.split_once("charset=")?;
    let label = said.trim_start_matches(['"', '\'']);
    let end = label.find(|c: char| !(c.is_ascii_alphanumeric() || "-_:.".contains(c)));
    Encoding::for_label(label[..end.unwrap_or(label.len())].as_bytes())
}

use std::{error::Error, sync::Arc, time::Duration};

use reqwest::{
    Client, Method, Response, StatusCode, Url,
    header::{self, HeaderMap, HeaderName, HeaderValue},
    redirect,
};
use serde::Serialize;
use tool::{
    HttpRequestDomain,
    api::{Base64, HttpRequest},
};

use super::{HttpRequestError, public_addresses::PublicAddressesOnly};

const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const TIME_LIMIT: Duration = Duration::from_secs(60);
/// They are about the connection, which is the app's.
const HEADERS_OF_THE_CONNECTION: [HeaderName; 7] = [
    header::HOST,
    header::CONTENT_LENGTH,
    header::CONNECTION,
    header::TRANSFER_ENCODING,
    header::UPGRADE,
    header::TE,
    header::TRAILER,
];
/// They are for the domain the tool sent them to, and no other.
const HEADERS_WITH_SECRETS: [HeaderName; 2] = [header::AUTHORIZATION, header::COOKIE];

/// Whatever its status: a 404 is a response too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpResponse {
    /// Where it came from at last, if the request was redirected.
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Base64,
}

/// One the app could send, if the person lets it go to its domain.
pub(super) struct CheckedHttpRequest {
    pub domain: HttpRequestDomain,
    url: Url,
    method: Method,
    headers: HeaderMap,
    body: Option<Vec<u8>>,
}

impl CheckedHttpRequest {
    pub fn check(request: HttpRequest) -> Result<Self, String> {
        let (url, domain) = parse_url(&request.url)?;
        let method = Method::from_bytes(request.method.to_ascii_uppercase().as_bytes())
            .ok()
            .filter(|method| ![Method::CONNECT, Method::TRACE].contains(method))
            .ok_or_else(|| format!("\"{}\" is not a method to ask with", request.method))?;
        let body = request.body.map(|Base64(bytes)| bytes);
        if body
            .as_ref()
            .is_some_and(|body| body.len() > MAX_BODY_BYTES)
        {
            return Err("the body of the request weighs more than 10 MB".to_string());
        }
        Ok(CheckedHttpRequest {
            domain,
            url,
            method,
            headers: parse_headers(&request.headers)?,
            body,
        })
    }

    /// As a browser's `fetch` does.
    fn redirected(mut self, status: StatusCode, location: &str) -> Result<Self, String> {
        let (url, domain) = parse_url(location)?;
        let becomes_get = match status {
            StatusCode::SEE_OTHER => self.method != Method::HEAD,
            StatusCode::MOVED_PERMANENTLY | StatusCode::FOUND => self.method == Method::POST,
            _ => false,
        };
        if becomes_get {
            self.method = Method::GET;
            self.body = None;
            self.headers.remove(header::CONTENT_TYPE);
        }
        if domain != self.domain {
            for secret in HEADERS_WITH_SECRETS {
                self.headers.remove(secret);
            }
        }
        Ok(CheckedHttpRequest {
            domain,
            url,
            ..self
        })
    }
}

fn parse_url(text: &str) -> Result<(Url, HttpRequestDomain), String> {
    let url = Url::parse(text).map_err(|error| format!("\"{text}\" is not a URL: {error}"))?;
    if url.scheme() != "https" {
        return Err("a tool's HTTP requests go only to URLs that begin with https://".to_string());
    }
    if url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return Err("the URL must have no port, user or password".to_string());
    }
    let host = url.host_str().unwrap_or_default();
    let domain = host
        .parse()
        .map_err(|_| format!("\"{host}\" is not a domain on the internet"))?;
    Ok((url, domain))
}

fn parse_headers(said: &[(String, String)]) -> Result<HeaderMap, String> {
    let mut headers = HeaderMap::new();
    for (name, value) in said {
        let wrong = || format!("\"{name}\" is not a header a request can have");
        let parsed = HeaderName::from_bytes(name.as_bytes()).map_err(|_| wrong())?;
        if HEADERS_OF_THE_CONNECTION.contains(&parsed) {
            return Err(format!("the app itself sets the header \"{name}\""));
        }
        headers.append(parsed, header_value(value).ok_or_else(wrong)?);
    }
    Ok(headers)
}

/// A page has each byte of a header as a character, and takes no other.
fn header_value(said: &str) -> Option<HeaderValue> {
    let bytes: Result<Vec<u8>, _> = said.chars().map(u8::try_from).collect();
    HeaderValue::from_bytes(&bytes.ok()?).ok()
}

#[derive(Clone)]
pub(in crate::runtime) struct HttpRequestSender {
    client: Client,
    /// Stands for every domain.
    #[cfg(any(test, feature = "test-server"))]
    pub(super) test_server: Option<std::net::SocketAddr>,
}

impl HttpRequestSender {
    pub fn new() -> Self {
        // It keeps no cookies: one tool's session must not serve another.
        let client = Client::builder()
            // The system's certificates are out of OpenSSL's reach on Android.
            .use_rustls_tls()
            .https_only(!cfg!(any(test, feature = "test-server")))
            .dns_resolver(Arc::new(PublicAddressesOnly))
            // Each is looked at first: it may lead where the tool can't go.
            .redirect(redirect::Policy::none())
            .referer(false)
            .timeout(TIME_LIMIT)
            .user_agent("PocketTools (https://pockettools.ai)")
            .build()
            .expect("plain settings");
        HttpRequestSender {
            client,
            #[cfg(any(test, feature = "test-server"))]
            test_server: test_server_from_environment(),
        }
    }

    /// If it leads to a domain the person has to decide about, it answers that:
    /// once they do, it is sent again from the start.
    pub(super) async fn send(
        &self,
        mut request: CheckedHttpRequest,
        check_is_let: impl Fn(&HttpRequestDomain) -> Result<(), HttpRequestError>,
    ) -> Result<HttpResponse, HttpRequestError> {
        // Another could do twice what it does.
        let can_be_sent_again = [Method::GET, Method::HEAD].contains(&request.method);
        for _ in 0..=MAX_REDIRECTS {
            let response = self.send_once(&request).await;
            let response = response.map_err(HttpRequestError::Failed)?;
            let Some(location) = redirect_location(&request.url, &response) else {
                let read = read_response(&request, response).await;
                return read.map_err(HttpRequestError::Failed);
            };
            let redirected = request.redirected(response.status(), &location);
            request = redirected.map_err(HttpRequestError::Failed)?;
            let domain = &request.domain;
            check_is_let(domain).map_err(|refused| match refused {
                HttpRequestError::DecisionNeeded(_) if can_be_sent_again => refused,
                HttpRequestError::DecisionNeeded(_) => HttpRequestError::Failed(format!(
                    "it redirects to {domain}, which the person has not let the tool connect to yet"
                )),
                HttpRequestError::Failed(why) => {
                    HttpRequestError::Failed(format!("it redirects to {domain}: {why}"))
                }
            })?;
        }
        Err(HttpRequestError::Failed(
            "it redirects from one URL to another without end".to_string(),
        ))
    }

    async fn send_once(&self, request: &CheckedHttpRequest) -> Result<Response, String> {
        let mut sending = self
            .client
            .request(request.method.clone(), self.url_to_connect_to(request))
            .headers(request.headers.clone());
        if let Some(body) = &request.body {
            sending = sending.body(body.clone());
        }
        #[cfg(any(test, feature = "test-server"))]
        let sending = sending.header("x-domain", request.domain.to_string());
        sending
            .send()
            .await
            .map_err(|error| not_reached(&request.domain, error))
    }

    #[cfg(not(any(test, feature = "test-server")))]
    fn url_to_connect_to(&self, request: &CheckedHttpRequest) -> Url {
        request.url.clone()
    }

    #[cfg(any(test, feature = "test-server"))]
    fn url_to_connect_to(&self, request: &CheckedHttpRequest) -> Url {
        let mut url = request.url.clone();
        if let Some(server) = self.test_server {
            url.set_scheme("http").unwrap();
            url.set_ip_host(server.ip()).unwrap();
            url.set_port(Some(server.port())).unwrap();
        }
        url
    }
}

/// For the end-to-end tests.
#[cfg(any(test, feature = "test-server"))]
fn test_server_from_environment() -> Option<std::net::SocketAddr> {
    let address = std::env::var("HTTP_REQUESTS_TEST_SERVER").ok()?;
    Some(address.parse().expect("an address and a port"))
}

fn not_reached(domain: &HttpRequestDomain, error: reqwest::Error) -> String {
    if error.is_timeout() {
        return format!("{domain} took too long to answer");
    }
    format!("{domain} can't be reached now: {}", root_cause(&error))
}

/// The error itself says only that it could not send the request.
fn root_cause(error: &dyn Error) -> String {
    let mut cause = error;
    while let Some(source) = cause.source() {
        cause = source;
    }
    cause.to_string()
}

fn redirect_location(from: &Url, response: &Response) -> Option<String> {
    let redirects = matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308);
    if !redirects {
        return None;
    }
    let location = response.headers().get(header::LOCATION)?.to_str().ok()?;
    Some(from.join(location).ok()?.to_string())
}

async fn read_response(
    request: &CheckedHttpRequest,
    mut response: Response,
) -> Result<HttpResponse, String> {
    let status = response.status();
    let headers = response.headers().iter().map(|(name, value)| {
        let value = value.as_bytes().iter().map(|byte| char::from(*byte));
        (name.to_string(), value.collect())
    });
    let headers = headers.collect();
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| not_reached(&request.domain, error))?
    {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err("the response weighs more than 10 MB".to_string());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(HttpResponse {
        url: request.url.to_string(),
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or_default().to_string(),
        headers,
        body: Base64(body),
    })
}

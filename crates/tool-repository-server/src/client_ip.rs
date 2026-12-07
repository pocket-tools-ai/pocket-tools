use std::net::{IpAddr, SocketAddr};

use axum::{extract::ConnectInfo, http::Request};
use tower_governor::{GovernorError, key_extractor::KeyExtractor};

/// Where the client's address comes from, for rate limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum ClientIpSource {
    /// The socket's peer: for a server reached directly.
    Peer,
    /// The last address in `X-Forwarded-For`, the one our own proxy added:
    /// for a server behind one reverse proxy, such as Caddy. Earlier entries
    /// are whatever the client sent, so they are never trusted.
    RightmostForwardedFor,
}

#[derive(Clone, Copy, Debug)]
pub struct ClientIp(pub ClientIpSource);

impl KeyExtractor for ClientIp {
    type Key = IpAddr;

    fn extract<T>(&self, request: &Request<T>) -> Result<IpAddr, GovernorError> {
        let found = match self.0 {
            ClientIpSource::Peer => peer(request),
            ClientIpSource::RightmostForwardedFor => rightmost_forwarded_for(request),
        };
        found.ok_or(GovernorError::UnableToExtractKey)
    }
}

fn peer<T>(request: &Request<T>) -> Option<IpAddr> {
    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(address)| address.ip())
}

fn rightmost_forwarded_for<T>(request: &Request<T>) -> Option<IpAddr> {
    request
        .headers()
        .get_all("x-forwarded-for")
        .iter()
        .next_back()?
        .to_str()
        .ok()?
        .rsplit(',')
        .next()?
        .trim()
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_address_our_proxy_added_counts() {
        let request = Request::builder()
            .header("x-forwarded-for", "1.1.1.1, 2.2.2.2")
            .body(())
            .unwrap();
        assert_eq!(
            ClientIp(ClientIpSource::RightmostForwardedFor)
                .extract(&request)
                .unwrap(),
            "2.2.2.2".parse::<IpAddr>().unwrap()
        );
        assert!(ClientIp(ClientIpSource::Peer).extract(&request).is_err());
    }
}

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

const MAX_DOMAIN_CHARS: usize = 253;
const MAX_LABEL_CHARS: usize = 63;
/// Names that a home or office network gives its own devices.
const NOT_ON_THE_INTERNET: [&str; 7] = [
    "localhost",
    "local",
    "localdomain",
    "internal",
    "lan",
    "home",
    "arpa",
];

/// A host on the internet that a tool's HTTP requests may go to, such as `lrclib.net`. It
/// stands for itself alone: `www.lrclib.net` is another.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(try_from = "String", into = "String")]
#[specta(type = String)]
pub struct HttpRequestDomain(String);

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
#[error(
    "\"{0}\" is not a domain: write only its host, in lowercase, such as \"lrclib.net\", without https:// or a path"
)]
pub struct NotAnHttpRequestDomain(String);

impl FromStr for HttpRequestDomain {
    type Err = NotAnHttpRequestDomain;

    fn from_str(text: &str) -> Result<Self, NotAnHttpRequestDomain> {
        let labels: Vec<&str> = text.split('.').collect();
        let last = labels.last().copied().unwrap_or_default();
        let is_domain = text.len() <= MAX_DOMAIN_CHARS
            && labels.len() >= 2
            && labels.iter().all(|label| is_label(label))
            // An IP address ends in a number.
            && !last.starts_with(|c: char| c.is_ascii_digit())
            && !NOT_ON_THE_INTERNET.contains(&last);
        is_domain
            .then(|| HttpRequestDomain(text.to_string()))
            .ok_or_else(|| NotAnHttpRequestDomain(text.to_string()))
    }
}

fn is_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= MAX_LABEL_CHARS
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl TryFrom<String> for HttpRequestDomain {
    type Error = NotAnHttpRequestDomain;

    fn try_from(text: String) -> Result<Self, NotAnHttpRequestDomain> {
        text.parse()
    }
}

impl From<HttpRequestDomain> for String {
    fn from(domain: HttpRequestDomain) -> String {
        domain.0
    }
}

impl fmt::Display for HttpRequestDomain {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_domain_is_a_host_on_the_internet_and_nothing_more() {
        for domain in ["lrclib.net", "acordes.lacuerda.net", "xn--acords-0ta.cat"] {
            assert_eq!(
                domain.parse::<HttpRequestDomain>().unwrap().to_string(),
                domain
            );
        }
        for other in [
            "",
            "lrclib",
            "https://lrclib.net",
            "lrclib.net/api",
            "lrclib.net:8080",
            "me@lrclib.net",
            "LRCLIB.net",
            "*.lrclib.net",
            "lrclib..net",
            "lrclib.net.",
            "-lrclib.net",
            "acords català.cat",
        ] {
            assert!(other.parse::<HttpRequestDomain>().is_err(), "{other}");
        }
    }

    #[test]
    fn what_is_on_the_persons_own_network_is_no_domain() {
        for own in [
            "localhost",
            "tool.localhost",
            "printer.local",
            "router.lan",
            "192.168.1.1",
            "127.1",
            "metadata.google.internal",
        ] {
            assert!(own.parse::<HttpRequestDomain>().is_err(), "{own}");
        }
    }
}

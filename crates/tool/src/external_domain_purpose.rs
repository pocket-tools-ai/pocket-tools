use std::fmt;

use serde::{Deserialize, Serialize};

/// It has to be read at a glance.
const MAX_PURPOSE_CHARS: usize = 80;

/// Why a tool needs a domain, as whoever made it tells the person who has to
/// let it: "trobar la lletra de les cançons". Nobody checks that it is true.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(try_from = "String", into = "String")]
#[specta(type = String)]
pub struct ExternalDomainPurpose(String);

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
#[error(
    "say in one line of {MAX_PURPOSE_CHARS} characters at most why the tool needs each of its externalDomains, for the person who has to let it, such as {{ \"lrclib.net\": \"find the lyrics of the songs\" }}"
)]
pub struct NotAnExternalDomainPurpose;

impl TryFrom<String> for ExternalDomainPurpose {
    type Error = NotAnExternalDomainPurpose;

    fn try_from(text: String) -> Result<Self, NotAnExternalDomainPurpose> {
        let text = text.trim();
        let is_purpose = !text.is_empty()
            && text.chars().count() <= MAX_PURPOSE_CHARS
            && !text.chars().any(char::is_control);
        is_purpose
            .then(|| ExternalDomainPurpose(text.to_string()))
            .ok_or(NotAnExternalDomainPurpose)
    }
}

impl From<ExternalDomainPurpose> for String {
    fn from(purpose: ExternalDomainPurpose) -> String {
        purpose.0
    }
}

impl fmt::Display for ExternalDomainPurpose {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_purpose_is_said_and_fits_in_a_line() {
        let purpose = |text: &str| ExternalDomainPurpose::try_from(text.to_string());
        let lyrics = purpose(" trobar la lletra de les cançons ").unwrap();
        assert_eq!(lyrics.to_string(), "trobar la lletra de les cançons");
        for other in ["", "  ", "one\nand another", &"a".repeat(81)] {
            assert!(purpose(other).is_err(), "{other:?}");
        }
    }
}

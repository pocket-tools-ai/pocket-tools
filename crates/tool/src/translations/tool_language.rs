use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// A language a tool has its texts in, such as `ca` or `pt-BR`.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(try_from = "String", into = "String")]
#[specta(type = String)]
pub struct ToolLanguage(String);

#[derive(thiserror::Error, Clone, Debug, PartialEq, Eq)]
#[error("\"{0}\" is not a language: write its code, such as \"ca\", \"en\" or \"pt-BR\"")]
pub struct NotAToolLanguage(String);

impl ToolLanguage {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// `device_language` is as a device says it: `ca-ES`, `ca_ES` or `ca-ES-valencia`.
    pub(crate) fn is_exactly(&self, device_language: &str) -> bool {
        self.0
            .eq_ignore_ascii_case(&device_language.replace('_', "-"))
    }

    /// Whatever the region: `pt-BR` serves who reads `pt-PT`.
    pub(crate) fn serves_who_reads(&self, device_language: &str) -> bool {
        without_region(&self.0).eq_ignore_ascii_case(without_region(device_language))
    }
}

fn without_region(language: &str) -> &str {
    language.split(['-', '_']).next().unwrap_or_default()
}

fn is_language_code(part: &str) -> bool {
    matches!(part.len(), 2 | 3) && part.chars().all(|c| c.is_ascii_lowercase())
}

fn is_script_code(part: &str) -> bool {
    part.len() == 4
        && part.starts_with(|c: char| c.is_ascii_uppercase())
        && part.chars().skip(1).all(|c| c.is_ascii_lowercase())
}

fn is_region_code(part: &str) -> bool {
    (part.len() == 2 && part.chars().all(|c| c.is_ascii_uppercase()))
        || (part.len() == 3 && part.chars().all(|c| c.is_ascii_digit()))
}

impl FromStr for ToolLanguage {
    type Err = NotAToolLanguage;

    fn from_str(text: &str) -> Result<Self, NotAToolLanguage> {
        let parts: Vec<&str> = text.split('-').collect();
        let is_language = match parts[..] {
            [language] => is_language_code(language),
            [language, other] => {
                is_language_code(language) && (is_script_code(other) || is_region_code(other))
            }
            [language, script, region] => {
                is_language_code(language) && is_script_code(script) && is_region_code(region)
            }
            _ => false,
        };
        is_language
            .then(|| ToolLanguage(text.to_string()))
            .ok_or_else(|| NotAToolLanguage(text.to_string()))
    }
}

impl TryFrom<String> for ToolLanguage {
    type Error = NotAToolLanguage;

    fn try_from(text: String) -> Result<Self, NotAToolLanguage> {
        text.parse()
    }
}

impl From<ToolLanguage> for String {
    fn from(language: ToolLanguage) -> String {
        language.0
    }
}

impl fmt::Display for ToolLanguage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_written_in_one_way_only() {
        for language in [
            "ca",
            "en",
            "ast",
            "pt-BR",
            "zh-Hant",
            "zh-Hant-TW",
            "es-419",
        ] {
            assert!(language.parse::<ToolLanguage>().is_ok(), "{language}");
        }
        for other in [
            "",
            "c",
            "CA",
            "ca_ES",
            "pt-br",
            "català",
            "ca-",
            "ca-ES-valencia",
        ] {
            assert!(other.parse::<ToolLanguage>().is_err(), "{other}");
        }
    }
}

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Names a tool everywhere: its owner's public key and a random nonce, as
/// `<owner>.<nonce>` in hex. Whoever has it knows who owns the tool before
/// anything has synced, and nobody else can sign as the owner.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ToolKey {
    owner: String,
    nonce: String,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
#[error("{0} is not a tool's key")]
pub struct NotAToolKey(pub String);

impl ToolKey {
    /// A new tool owned by `owner`.
    pub fn generate(owner: &str) -> Self {
        let nonce: [u8; 16] = rand::random();
        ToolKey {
            owner: owner.to_ascii_lowercase(),
            nonce: nonce.iter().map(|byte| format!("{byte:02x}")).collect(),
        }
    }

    /// The public key that owns the tool, in hex.
    pub fn owner(&self) -> &str {
        &self.owner
    }
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl FromStr for ToolKey {
    type Err = NotAToolKey;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let not_a_key = || NotAToolKey(text.to_string());
        let (owner, nonce) = text.split_once('.').ok_or_else(not_a_key)?;
        // Lowercase only: the key names a topic, so one tool must have one
        // spelling.
        if !is_hex(owner, 64) || !is_hex(nonce, 32) {
            return Err(not_a_key());
        }
        Ok(ToolKey {
            owner: owner.to_string(),
            nonce: nonce.to_string(),
        })
    }
}

impl fmt::Display for ToolKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.owner, self.nonce)
    }
}

impl Serialize for ToolKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ToolKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_reads_back_as_written() {
        let key = ToolKey::generate(&"ab".repeat(32));
        assert_eq!(key.to_string().parse::<ToolKey>().unwrap(), key);
        assert_eq!(key.owner(), "ab".repeat(32));
    }

    #[test]
    fn anything_else_is_not_a_key() {
        for refused in [
            String::new(),
            "ab".repeat(32),
            format!("{}.{}", "ab".repeat(32), "cd".repeat(15)),
            format!("{}.{}", "AB".repeat(32), "cd".repeat(16)),
            format!("{}.{}.x", "ab".repeat(32), "cd".repeat(16)),
            format!("{}.{}", "zz".repeat(32), "cd".repeat(16)),
        ] {
            assert!(refused.parse::<ToolKey>().is_err(), "{refused}");
        }
    }
}

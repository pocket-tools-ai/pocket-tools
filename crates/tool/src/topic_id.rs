use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Names a topic on every device: the hash p2panda knows it by, written as
/// hex wherever it leaves Rust.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TopicId([u8; 32]);

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
#[error("{0} is not a topic id")]
pub struct NotATopicId(pub String);

impl TopicId {
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl From<[u8; 32]> for TopicId {
    fn from(bytes: [u8; 32]) -> Self {
        TopicId(bytes)
    }
}

impl From<blake3::Hash> for TopicId {
    fn from(hash: blake3::Hash) -> Self {
        TopicId(*hash.as_bytes())
    }
}

impl FromStr for TopicId {
    type Err = NotATopicId;

    fn from_str(hex: &str) -> Result<Self, Self::Err> {
        blake3::Hash::from_hex(hex)
            .map(TopicId::from)
            .map_err(|_| NotATopicId(hex.to_string()))
    }
}

impl fmt::Display for TopicId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(blake3::Hash::from_bytes(self.0).to_hex().as_str())
    }
}

impl fmt::Debug for TopicId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TopicId({self})")
    }
}

impl Serialize for TopicId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for TopicId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

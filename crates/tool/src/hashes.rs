//! The hashes a tool is known by, each its own type so one can't stand in
//! for another. All are BLAKE3, written as 64 lowercase hex digits wherever
//! they are stored or sent, as they were when they were strings.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::layout::is_hash;

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("{0:?} is not 64 lowercase hex digits")]
pub struct NotAHash(pub String);

macro_rules! hash_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name(blake3::Hash);

        impl $name {
            pub fn of(bytes: &[u8]) -> Self {
                Self(blake3::hash(bytes))
            }

            pub fn as_bytes(&self) -> &[u8; 32] {
                self.0.as_bytes()
            }
        }

        impl From<blake3::Hash> for $name {
            fn from(hash: blake3::Hash) -> Self {
                Self(hash)
            }
        }

        impl From<[u8; 32]> for $name {
            fn from(bytes: [u8; 32]) -> Self {
                Self(blake3::Hash::from_bytes(bytes))
            }
        }

        // By bytes, which orders them as their hex does.
        impl Ord for $name {
            fn cmp(&self, other: &Self) -> std::cmp::Ordering {
                self.as_bytes().cmp(other.as_bytes())
            }
        }

        impl PartialOrd for $name {
            fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.0.to_hex().as_str())
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({self})", stringify!($name))
            }
        }

        // Only the lowercase hex a hash is written as: the same hash never
        // has two spellings.
        impl FromStr for $name {
            type Err = NotAHash;

            fn from_str(hex: &str) -> Result<Self, NotAHash> {
                if !is_hash(hex) {
                    return Err(NotAHash(hex.to_string()));
                }
                blake3::Hash::from_hex(hex)
                    .map(Self)
                    .map_err(|_| NotAHash(hex.to_string()))
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let hex = String::deserialize(deserializer)?;
                hex.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

hash_type!(
    /// A bundle: the iroh-blobs collection of its files, which a version
    /// names and a link names.
    BundleHash
);

hash_type!(
    /// Bytes an operation names, kept in the device's blob store.
    BlobHash
);

hash_type!(
    /// A bundle's rules files: what an operation says it was written under.
    RulesHash
);

hash_type!(
    /// The network a tool's data lives in.
    NetworkId
);

hash_type!(
    /// Names a topic on every device: the hash p2panda knows it by.
    TopicId
);

// A bundle that is nobody's tool yet stands alone in the network of its
// rules.
impl From<RulesHash> for NetworkId {
    fn from(rules: RulesHash) -> Self {
        Self(rules.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_is_written_as_it_was_as_a_string() {
        let hash = BundleHash::of(b"a zip");
        let hex = blake3::hash(b"a zip").to_hex().to_string();
        assert_eq!(hash.to_string(), hex);
        assert_eq!(serde_json::to_value(hash).unwrap(), serde_json::json!(hex));
        assert_eq!(hex.parse::<BundleHash>(), Ok(hash));
    }

    #[test]
    fn only_lowercase_hex_is_a_hash() {
        let upper = BundleHash::of(b"a zip").to_string().to_uppercase();
        assert!(upper.parse::<BundleHash>().is_err());
        assert!("abc".parse::<RulesHash>().is_err());
        assert!(serde_json::from_str::<NetworkId>("\"\"").is_err());
    }
}

//! What a tool and its data are known by, each its own type so one can't
//! stand in for another: the hashes, all BLAKE3, and the keys and ids that
//! are bytes of another kind. Each is written as lowercase hex wherever it
//! is stored or sent, and reading that hex is the only check there is.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("{text:?} is not {digits} lowercase hex digits")]
pub struct NotHex {
    pub text: String,
    pub digits: usize,
}

// Only lowercase: the same bytes never have two spellings.
fn bytes_of_hex<const N: usize>(hex: &str) -> Result<[u8; N], NotHex> {
    let not_hex = || NotHex {
        text: hex.to_string(),
        digits: N * 2,
    };
    let digit = |digit: u8| match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    };
    let digits = hex.as_bytes();
    if digits.len() != N * 2 {
        return Err(not_hex());
    }
    let mut bytes = [0; N];
    for (byte, pair) in bytes.iter_mut().zip(digits.chunks_exact(2)) {
        let (high, low) = digit(pair[0]).zip(digit(pair[1])).ok_or_else(not_hex)?;
        *byte = high << 4 | low;
    }
    Ok(bytes)
}

macro_rules! hex_type {
    ($(#[$meta:meta])* $name:ident, $len:literal) => {
        $(#[$meta])*
        // Ordered by bytes, which is how their hex orders them.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name([u8; $len]);

        impl $name {
            pub fn as_bytes(&self) -> &[u8; $len] {
                &self.0
            }
        }

        impl From<[u8; $len]> for $name {
            fn from(bytes: [u8; $len]) -> Self {
                Self(bytes)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                for byte in self.0 {
                    write!(f, "{byte:02x}")?;
                }
                Ok(())
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({self})", stringify!($name))
            }
        }

        impl FromStr for $name {
            type Err = NotHex;

            fn from_str(hex: &str) -> Result<Self, NotHex> {
                bytes_of_hex(hex).map(Self)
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

        impl specta::Type for $name {
            fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
                String::definition(types)
            }
        }
    };
}

macro_rules! hash_type {
    ($(#[$meta:meta])* $name:ident) => {
        hex_type!($(#[$meta])* $name, 32);

        impl $name {
            pub fn of(bytes: &[u8]) -> Self {
                Self(*blake3::hash(bytes).as_bytes())
            }
        }

        impl From<blake3::Hash> for $name {
            fn from(hash: blake3::Hash) -> Self {
                Self(*hash.as_bytes())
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

hash_type!(
    /// An operation: the hash of its signed header.
    OpHash
);

impl OpHash {
    /// What its rules see as the hash of an operation its author has not
    /// signed yet, which has none: they are asked before it is signed, since
    /// what is in a log can't be taken back.
    pub const NOT_SIGNED_YET: OpHash = OpHash([0; 32]);
}

hex_type!(
    /// Who writes an operation, and who is in a private topic: the public
    /// key of their device. A key, not the hash of anything.
    Author,
    32
);

impl Author {
    /// A made-up author for a plain name, the same one each time: a tool's
    /// scenarios and the editor's stand-in say who writes with words like
    /// `marta`. Nobody holds the key that would sign as one.
    pub fn stand_in(name: &str) -> Self {
        Self(*blake3::hash(name.as_bytes()).as_bytes())
    }
}

hex_type!(
    /// Tells apart two tools the same author makes with the same rules.
    GenesisNonce,
    16
);

hex_type!(
    /// One log of a topic. An author has one log in a topic today, and may
    /// come to have several: a log is named by its id, never by its author.
    LogId,
    32
);

impl LogId {
    /// An author has one log in a topic for now, so the log's id is the
    /// author's key.
    pub fn of_author(author: Author) -> Self {
        Self(author.0)
    }

    pub fn author(&self) -> Author {
        Author(self.0)
    }
}

// A bundle that is nobody's tool yet stands alone in the network of its
// rules.
impl From<RulesHash> for NetworkId {
    fn from(rules: RulesHash) -> Self {
        Self(rules.0)
    }
}

// A bundle travels as a blob like any other an operation names.
impl From<BundleHash> for BlobHash {
    fn from(bundle: BundleHash) -> Self {
        Self(bundle.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_is_written_as_blake3_writes_it() {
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
        assert!("zz".repeat(32).parse::<OpHash>().is_err());
        assert!(serde_json::from_str::<NetworkId>("\"\"").is_err());
    }

    #[test]
    fn keys_and_ids_are_hex_of_their_own_length() {
        let author = Author::from([0xab; 32]);
        assert_eq!(author.to_string(), "ab".repeat(32));
        assert_eq!("ab".repeat(32).parse::<Author>(), Ok(author));
        assert_eq!(LogId::of_author(author).author(), author);
        assert!("ab".repeat(32).parse::<GenesisNonce>().is_err());
        assert_eq!(
            "0f".repeat(16).parse::<GenesisNonce>(),
            Ok(GenesisNonce::from([0x0f; 16]))
        );
    }

    #[test]
    fn a_stand_in_author_is_the_same_for_the_same_name() {
        assert_eq!(Author::stand_in("marta"), Author::stand_in("marta"));
        assert_ne!(Author::stand_in("marta"), Author::stand_in("joan"));
    }
}

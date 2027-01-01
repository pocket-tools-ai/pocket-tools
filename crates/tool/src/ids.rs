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

macro_rules! hex_type_kept_from_the_interface {
    ($(#[$meta:meta])* $name:ident, $len:literal) => {
        $(#[$meta])*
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
    };
}

macro_rules! hex_type {
    ($(#[$meta:meta])* $name:ident, $length:literal) => {
        hex_type_kept_from_the_interface!($(#[$meta])* $name, $length);

        impl specta::Type for $name {
            fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
                String::definition(types)
            }
        }
    };
}

macro_rules! made_by_hashing {
    ($name:ident) => {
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

macro_rules! hash_type {
    ($(#[$meta:meta])* $name:ident) => {
        hex_type!($(#[$meta])* $name, 32);
        made_by_hashing!($name);
    };
}

hash_type!(BundleHash);
hash_type!(BlobHash);
hash_type!(RulesHash);
hash_type!(
    /// Says which tool it is, the same on every device that has it, and lets
    /// nobody in: a page of another domain sees it in the tool's address.
    ToolId
);
hash_type!(TopicId);
hash_type!(OpHash);
hash_type!(VersionHash);
hash_type!(DefinitionHash);

// It has no type for the interface, so that no command can answer one.
hex_type_kept_from_the_interface!(
    /// Of a tool's p2panda network. Whoever has it can join, and work out the
    /// tool's public topics, so only who has the tool may: it is in no address,
    /// and nothing of it reaches a page.
    NetworkId,
    32
);
made_by_hashing!(NetworkId);

impl NetworkId {
    pub fn tool_id(self) -> ToolId {
        ToolId(blake3::derive_key(
            "Pocket Tools, the id of a tool",
            &self.0,
        ))
    }
}

// A device's public key, not a hash.
hex_type!(Author, 32);

impl Author {
    // The same made-up key for a name every time. Nobody has its secret.
    pub fn fictional(name: &str) -> Self {
        Self(*blake3::hash(name.as_bytes()).as_bytes())
    }
}

hex_type!(GenesisNonce, 16);

// What an invite link carries: it stands for a tool only at the relay, and
// only until the tool's author resets the link.
hex_type!(InviteCode, 16);

// Not to be taken for the author: one may come to have several logs in a topic.
hex_type!(LogId, 32);

impl LogId {
    pub fn of_author(author: Author) -> Self {
        Self(author.0)
    }

    pub fn author(&self) -> Author {
        Author(self.0)
    }
}

impl From<BundleHash> for BlobHash {
    fn from(bundle: BundleHash) -> Self {
        Self(bundle.0)
    }
}

macro_rules! link_name {
    ($name:ident) => {
        impl $name {
            /// In base64url, shorter than hex.
            pub fn link_name(&self) -> String {
                use base64::Engine;
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(self.0)
            }

            pub fn from_link_name(name: &str) -> Option<Self> {
                use base64::Engine;
                let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
                    .decode(name)
                    .ok()?;
                Some(Self(bytes.try_into().ok()?))
            }
        }
    };
}

link_name!(BundleHash);
link_name!(InviteCode);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_a_bundle_in_43_characters_and_only_as_written() {
        let hash = BundleHash::of(b"a zip");
        let name = hash.link_name();
        assert_eq!(name.len(), 43);
        assert_eq!(BundleHash::from_link_name(&name), Some(hash));
        assert_eq!(BundleHash::from_link_name(&name[1..]), None);
        assert_eq!(BundleHash::from_link_name(&hash.to_string()), None);
    }

    #[test]
    fn a_link_names_an_invite_code_in_22_characters_and_only_as_written() {
        let code = InviteCode::from([0xfb; 16]);
        let name = code.link_name();
        assert_eq!(name.len(), 22);
        assert_eq!(InviteCode::from_link_name(&name), Some(code));
        assert_eq!(InviteCode::from_link_name(&name[1..]), None);
        assert_eq!(InviteCode::from_link_name(&code.to_string()), None);
        let bundle = BundleHash::of(b"a zip").link_name();
        assert_eq!(InviteCode::from_link_name(&bundle), None);
    }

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
        assert!(serde_json::from_str::<ToolId>("\"\"").is_err());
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
    fn a_tool_is_known_by_its_network_and_not_the_other_way_round() {
        let network = NetworkId::of(b"network");
        assert_eq!(network.tool_id(), network.tool_id());
        assert_ne!(network.tool_id(), NetworkId::of(b"another").tool_id());
        assert_ne!(network.tool_id().as_bytes(), network.as_bytes());
        // Nor is it its plain hash, which something else may use.
        assert_ne!(network.tool_id(), ToolId::of(network.as_bytes()));
    }

    #[test]
    fn a_fictional_author_is_the_same_for_the_same_name() {
        assert_eq!(Author::fictional("marta"), Author::fictional("marta"));
        assert_ne!(Author::fictional("marta"), Author::fictional("joan"));
    }
}

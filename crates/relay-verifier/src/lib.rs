//! The relay keeps an operation only once p2panda's own checks pass, and
//! keeps it where its header says, and a blob only once its encoding matches
//! the hash it is stored under. Built to WebAssembly for the Edge Functions,
//! so it depends on p2panda-core alone: the `p2panda` crate brings the
//! network and the store, which do not build for WebAssembly.

#[cfg(target_arch = "wasm32")]
mod wasm;

use bao_tree::{BaoTree, BlockSize, ChunkRanges, io::sync::DecodeResponseIter};
use cbor_core::Value;
use p2panda_core::{
    Body, Hash, Header, Operation, SeqNum, Topic, VerifyingKey,
    operation::{HeaderError, validate_operation},
};

/// The app's extensions type is in the `p2panda` crate: they are read as
/// the CBOR they are.
type AnyExtensions = Value<'static>;

// Every variant of version 1 of p2panda's node extensions is a tuple
// `(version, variant, log_id, ..)`.
const EXTENSIONS_VERSION: u16 = 1;
const VARIANT_INDEX: usize = 1;
const LOG_ID_INDEX: usize = 2;
// p2panda's `BasicExtensions`, whose log id is derived from its topic. A
// space's operations name their space otherwise.
const BASIC_VARIANT: u16 = 0;

// iroh-blobs hashes blobs in groups of 16 chunks of 1 KiB.
const IROH_BLOCK_SIZE: BlockSize = BlockSize::from_chunk_log(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub author: VerifyingKey,
    pub log_id: Hash,
    pub seq: SeqNum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verified {
    pub place: Place,
    pub hash: Hash,
    /// The hash of the operation before it in its log; none for the first.
    pub backlink: Option<Hash>,
}

/// Every refusal of a header that says where it goes names that place, so
/// the relay can turn down that one log and keep the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotAHeader,
    NoLog,
    NotSigned(Place),
    NotItsBody(Place),
    /// Its log is another topic's: replayed into a topic it was not written
    /// in.
    NotOfTopic(Place),
}

// A header is `(version, verifying_key, signature, payload_size,
// payload_hash if payload_size > 0, seq_num, backlink if seq_num > 0,
// extensions)`.
const VERIFYING_KEY_INDEX: usize = 1;
const PAYLOAD_SIZE_INDEX: usize = 3;

/// Where a header whose signature is not its own says it goes, read from
/// its CBOR: decoding it as a header refuses it before saying.
fn claimed_place(header: &[u8]) -> Option<Place> {
    let cbor = cbor_core::DecodeOptions::new().decode(header).ok()?;
    let fields = cbor.as_array().ok()?;
    let author = fields.get(VERIFYING_KEY_INDEX)?.as_bytes().ok()?;
    let author = VerifyingKey::from_bytes(author.try_into().ok()?).ok()?;
    let payload_size = fields.get(PAYLOAD_SIZE_INDEX)?.to_u64().ok()?;
    let seq_index = PAYLOAD_SIZE_INDEX + if payload_size > 0 { 2 } else { 1 };
    let seq = fields.get(seq_index)?.to_u64().ok()?.try_into().ok()?;
    let (_, log_id) = variant_and_log_id(fields.last()?)?;
    Some(Place {
        author,
        log_id,
        seq,
    })
}

fn variant_and_log_id(extensions: &Value<'_>) -> Option<(u16, Hash)> {
    let fields = extensions.as_array().ok()?;
    if fields.first()?.to_u16().ok()? != EXTENSIONS_VERSION {
        return None;
    }
    let variant = fields.get(VARIANT_INDEX)?.to_u16().ok()?;
    let log_id = Hash::try_from(fields.get(LOG_ID_INDEX)?.as_bytes().ok()?).ok()?;
    Some((variant, log_id))
}

/// p2panda's `LogId::from_topic`.
fn log_id_of(topic: &Topic) -> Hash {
    Hash::digest(topic.as_bytes())
}

// Checked once per operation the Edge Function is sent: a large refusal costs
// nothing worth boxing it for.
#[allow(clippy::result_large_err)]
pub fn verified(topic: &Topic, header: &[u8], body: Option<&[u8]>) -> Result<Verified, Refusal> {
    let decoded = Header::<AnyExtensions>::decode(header);
    let header = match decoded {
        Ok(header) => header,
        Err(HeaderError::InvalidSignature) => {
            return Err(claimed_place(header).map_or(Refusal::NotAHeader, Refusal::NotSigned));
        }
        Err(_) => return Err(Refusal::NotAHeader),
    };
    let (variant, log_id) = variant_and_log_id(&header.extensions).ok_or(Refusal::NoLog)?;
    let place = Place {
        author: header.verifying_key,
        log_id,
        seq: header.seq_num,
    };
    if variant == BASIC_VARIANT && log_id != log_id_of(topic) {
        return Err(Refusal::NotOfTopic(place));
    }
    // p2panda takes an operation without its body as valid, since a body may
    // be deleted; the relay keeps what is stored first, so a header stored
    // without its body would keep the body out for good.
    if header.payload_size > 0 && body.is_none() {
        return Err(Refusal::NotItsBody(place));
    }
    let (hash, backlink) = (header.hash(), header.backlink);
    let operation = Operation::from_parts(header, body.map(Body::from_bytes));
    validate_operation(&operation).map_err(|_| Refusal::NotItsBody(place))?;
    Ok(Verified {
        place,
        hash,
        backlink,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlobRefusal {
    NoSize,
    NotItsHash,
    /// Bytes past the end of what a blob of its size encodes to.
    LongerThanItsSize,
}

pub fn verified_blob(hash: &[u8; 32], encoded: &[u8]) -> Result<(), BlobRefusal> {
    let (size, mut tree_and_data) = encoded
        .split_first_chunk::<8>()
        .ok_or(BlobRefusal::NoSize)?;
    let size = u64::from_le_bytes(*size);
    // The data alone would not fit in what came. Checked first: on wasm32 a
    // size past what memory can address makes the tree's arithmetic panic.
    if size > tree_and_data.len() as u64 {
        return Err(BlobRefusal::NotItsHash);
    }
    let tree = BaoTree::new(size, IROH_BLOCK_SIZE);
    let root = blake3::Hash::from_bytes(*hash);
    let all = ChunkRanges::all();
    for item in DecodeResponseIter::new(root, tree, &mut tree_and_data, &all) {
        item.map_err(|_| BlobRefusal::NotItsHash)?;
    }
    if !tree_and_data.is_empty() {
        return Err(BlobRefusal::LongerThanItsSize);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use p2panda::{
        SigningKey,
        operation::{Extensions, Header, LogId},
    };

    use super::*;

    fn first_of_a_log(author: &SigningKey, topic: Topic, body: &[u8]) -> Header {
        Header::builder()
            .body(body)
            .build(author, Extensions::from_topic(topic))
    }

    #[test]
    fn an_operation_is_placed_where_its_header_says() {
        let marta = SigningKey::generate();
        let topic = Topic::random();
        let first = first_of_a_log(&marta, topic, b"pomes");
        let second = Header::builder()
            .body(b"peres")
            .chain(1, first.hash())
            .build(&marta, Extensions::from_topic(topic));

        let verified = verified(&topic, &second.encode(), Some(b"peres")).unwrap();
        assert_eq!(
            verified,
            Verified {
                place: Place {
                    author: marta.verifying_key(),
                    log_id: Hash::from(*LogId::from_topic(topic).as_bytes()),
                    seq: 1,
                },
                hash: second.hash(),
                backlink: Some(first.hash()),
            }
        );
    }

    #[test]
    fn a_header_whose_signature_is_not_its_own_is_refused() {
        let marta = SigningKey::generate();
        let topic = Topic::random();
        let mut header = first_of_a_log(&marta, topic, b"pomes");
        header.verifying_key = SigningKey::generate().verifying_key();
        let refused = verified(&topic, &header.encode(), Some(b"pomes"));
        assert!(matches!(refused, Err(Refusal::NotSigned(place)) if place.seq == 0));
        assert_eq!(
            verified(&topic, b"no header", None),
            Err(Refusal::NotAHeader)
        );
    }

    #[test]
    fn a_body_the_header_was_not_signed_over_is_refused() {
        let topic = Topic::random();
        let header = first_of_a_log(&SigningKey::generate(), topic, b"pomes");
        let encoded = header.encode();
        assert!(matches!(
            verified(&topic, &encoded, Some(b"junk")),
            Err(Refusal::NotItsBody(_))
        ));
        assert!(matches!(
            verified(&topic, &encoded, None),
            Err(Refusal::NotItsBody(_))
        ));
    }

    #[test]
    fn an_operation_of_another_topic_is_refused() {
        let header = first_of_a_log(&SigningKey::generate(), Topic::random(), b"pomes");
        assert!(matches!(
            verified(&Topic::random(), &header.encode(), Some(b"pomes")),
            Err(Refusal::NotOfTopic(_))
        ));
    }

    fn encoded(data: &[u8]) -> (blake3::Hash, Vec<u8>) {
        let outboard = bao_tree::io::outboard::PreOrderMemOutboard::create(data, IROH_BLOCK_SIZE);
        let hash = outboard.root;
        let mut encoded = (data.len() as u64).to_le_bytes().to_vec();
        bao_tree::io::sync::encode_ranges_validated(
            data,
            outboard,
            &ChunkRanges::all(),
            &mut encoded,
        )
        .unwrap();
        (hash, encoded)
    }

    #[test]
    fn a_blob_is_kept_only_under_its_own_hash() {
        let data = vec![7u8; 100_000];
        let (hash, encoding) = encoded(&data);
        assert_eq!(verified_blob(hash.as_bytes(), &encoding), Ok(()));

        let other = blake3::hash(b"something else");
        assert_eq!(
            verified_blob(other.as_bytes(), &encoding),
            Err(BlobRefusal::NotItsHash)
        );
        let mut tampered = encoding.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 1;
        assert_eq!(
            verified_blob(hash.as_bytes(), &tampered),
            Err(BlobRefusal::NotItsHash)
        );
        let mut padded = encoding.clone();
        padded.extend([0; 10]);
        assert_eq!(
            verified_blob(hash.as_bytes(), &padded),
            Err(BlobRefusal::LongerThanItsSize)
        );
        assert_eq!(
            verified_blob(hash.as_bytes(), &[1, 2]),
            Err(BlobRefusal::NoSize)
        );
    }

    #[test]
    fn a_size_no_blob_could_have_is_refused() {
        let hash = blake3::hash(b"whatever");
        for size in [u64::MAX, u64::MAX / 2, 1 << 40, 1_000_000] {
            let mut encoding = size.to_le_bytes().to_vec();
            encoding.extend([0xab; 200_000]);
            assert_eq!(
                verified_blob(hash.as_bytes(), &encoding),
                Err(BlobRefusal::NotItsHash),
                "{size}"
            );
        }
    }
}

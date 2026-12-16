//! The relay keeps an operation only once p2panda's own checks pass, and
//! keeps it where its header says. Built to WebAssembly for the
//! `store-operations` Edge Function, so it depends on p2panda-core alone: the
//! `p2panda` crate brings the network and the store, which do not build for
//! WebAssembly.

#[cfg(target_arch = "wasm32")]
mod wasm;

use cbor_core::Value;
use p2panda_core::{
    Body, Hash, Header, Operation, SeqNum, VerifyingKey, operation::validate_operation,
};

/// The app's extensions type is in the `p2panda` crate: they are read as
/// the CBOR they are.
type AnyExtensions = Value<'static>;

// Every variant of version 1 of p2panda's node extensions is a tuple
// `(version, variant, log_id, ..)`.
const EXTENSIONS_VERSION: u16 = 1;
const LOG_ID_INDEX: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub author: VerifyingKey,
    pub log_id: Hash,
    pub seq: SeqNum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Refusal {
    /// Not a header, or not signed by the key inside it.
    NotSigned = 1,
    NoLog = 2,
    NotItsBody = 3,
}

fn log_id(extensions: &AnyExtensions) -> Option<Hash> {
    let fields = extensions.as_array().ok()?;
    if fields.first()?.to_u16().ok()? != EXTENSIONS_VERSION {
        return None;
    }
    Hash::try_from(fields.get(LOG_ID_INDEX)?.as_bytes().ok()?).ok()
}

pub fn verified_place(header: &[u8], body: Option<&[u8]>) -> Result<Place, Refusal> {
    // Decoding checks the signature over the header's own bytes.
    let header = Header::<AnyExtensions>::decode(header).map_err(|_| Refusal::NotSigned)?;
    let log_id = log_id(&header.extensions).ok_or(Refusal::NoLog)?;
    // p2panda takes an operation without its body as valid, since a body may
    // be deleted; the relay keeps what is stored first, so a header stored
    // without its body would keep the body out for good.
    if header.payload_size > 0 && body.is_none() {
        return Err(Refusal::NotItsBody);
    }
    let place = Place {
        author: header.verifying_key,
        log_id,
        seq: header.seq_num,
    };
    let operation = Operation::from_parts(header, body.map(Body::from_bytes));
    validate_operation(&operation).map_err(|_| Refusal::NotItsBody)?;
    Ok(place)
}

#[cfg(test)]
mod tests {
    use p2panda::{
        SigningKey, Topic,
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

        let place = verified_place(&second.encode(), Some(b"peres")).unwrap();
        assert_eq!(
            place,
            Place {
                author: marta.verifying_key(),
                log_id: Hash::from(*LogId::from_topic(topic).as_bytes()),
                seq: 1,
            }
        );
    }

    #[test]
    fn a_header_whose_signature_is_not_its_own_is_refused() {
        let header = first_of_a_log(&SigningKey::generate(), Topic::random(), b"pomes");
        let mut encoded = header.encode();
        let last = encoded.len() - 1;
        encoded[last] ^= 1;
        assert_eq!(
            verified_place(&encoded, Some(b"pomes")),
            Err(Refusal::NotSigned)
        );
        assert_eq!(verified_place(b"no header", None), Err(Refusal::NotSigned));
    }

    #[test]
    fn a_body_the_header_was_not_signed_over_is_refused() {
        let header = first_of_a_log(&SigningKey::generate(), Topic::random(), b"pomes");
        let encoded = header.encode();
        assert_eq!(
            verified_place(&encoded, Some(b"junk")),
            Err(Refusal::NotItsBody)
        );
        assert_eq!(verified_place(&encoded, None), Err(Refusal::NotItsBody));
    }
}

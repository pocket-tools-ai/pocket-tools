// The C ABI the Edge Functions call: they copy bytes into memory they asked
// `allocate` for, and read what was verified back from memory they handed
// over.

use p2panda_core::Topic;

use crate::{BlobRefusal, Place, Refusal, Verified, verified, verified_blob};

// author, log id, sequence number (little-endian), hash, whether there is
// a backlink, backlink.
const VERIFIED_LENGTH: usize = 32 + 32 + 8 + 32 + 1 + 32;

#[unsafe(no_mangle)]
pub extern "C" fn allocate(length: usize) -> *mut u8 {
    let mut bytes = Vec::<u8>::with_capacity(length);
    let pointer = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    pointer
}

/// # Safety
/// `pointer` came from `allocate(length)`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free(pointer: *mut u8, length: usize) {
    drop(unsafe { Vec::from_raw_parts(pointer, 0, length) });
}

fn write_place(out: &mut [u8], place: &Place) {
    out[..32].copy_from_slice(place.author.as_bytes());
    out[32..64].copy_from_slice(place.log_id.as_bytes());
    out[64..72].copy_from_slice(&u64::from(place.seq).to_le_bytes());
}

fn write_verified(out: &mut [u8], verified: &Verified) {
    write_place(out, &verified.place);
    out[72..104].copy_from_slice(verified.hash.as_bytes());
    out[104] = u8::from(verified.backlink.is_some());
    if let Some(backlink) = verified.backlink {
        out[105..137].copy_from_slice(backlink.as_bytes());
    }
}

/// Zero once the operation is valid and of `topic`, with what was verified
/// written to `out`. Otherwise 1 for not a header, 2 for no log, and 3 not
/// signed, 4 not its body, 5 not of the topic, each with its place written
/// to `out`.
///
/// # Safety
/// Each pointer and length is of bytes the caller wrote; `topic` is 32
/// bytes; `has_body` zero is an operation without a body; `out` has room
/// for `VERIFIED_LENGTH` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn verify(
    topic: *const u8,
    header: *const u8,
    header_length: usize,
    has_body: u32,
    body: *const u8,
    body_length: usize,
    out: *mut u8,
) -> u32 {
    let topic = unsafe { std::slice::from_raw_parts(topic, 32) };
    let topic = Topic::from(<[u8; 32]>::try_from(topic).expect("32 bytes"));
    let header = unsafe { std::slice::from_raw_parts(header, header_length) };
    let body = (has_body != 0).then(|| unsafe { std::slice::from_raw_parts(body, body_length) });
    let out = unsafe { std::slice::from_raw_parts_mut(out, VERIFIED_LENGTH) };
    match verified(&topic, header, body) {
        Ok(verified) => {
            write_verified(out, &verified);
            0
        }
        Err(Refusal::NotAHeader) => 1,
        Err(Refusal::NoLog) => 2,
        Err(Refusal::NotSigned(place)) => {
            write_place(out, &place);
            3
        }
        Err(Refusal::NotItsBody(place)) => {
            write_place(out, &place);
            4
        }
        Err(Refusal::NotOfTopic(place)) => {
            write_place(out, &place);
            5
        }
    }
}

/// Zero once `encoded` is the verified streaming encoding of the blob
/// `hash` names; otherwise 1 for no size, 2 not its hash, 3 longer than its
/// size.
///
/// # Safety
/// `hash` is 32 bytes and `encoded` `encoded_length` bytes the caller wrote.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn verify_blob(
    hash: *const u8,
    encoded: *const u8,
    encoded_length: usize,
) -> u32 {
    let hash = unsafe { std::slice::from_raw_parts(hash, 32) };
    let hash = <[u8; 32]>::try_from(hash).expect("32 bytes");
    let encoded = unsafe { std::slice::from_raw_parts(encoded, encoded_length) };
    match verified_blob(&hash, encoded) {
        Ok(()) => 0,
        Err(BlobRefusal::NoSize) => 1,
        Err(BlobRefusal::NotItsHash) => 2,
        Err(BlobRefusal::LongerThanItsSize) => 3,
    }
}

fn no_randomness(_: &mut [u8]) -> Result<(), getrandom::Error> {
    Err(getrandom::Error::UNSUPPORTED)
}
getrandom::register_custom_getrandom!(no_randomness);

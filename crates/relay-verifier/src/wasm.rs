// The C ABI the Edge Function calls: it copies bytes into memory it asked
// `allocate` for, and reads the place back from memory it handed `verify`.

use crate::verified_place;

const PLACE_LENGTH: usize = 32 + 32 + 8;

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

/// Zero once the operation is valid, with its author, its log id and its
/// sequence number (little-endian) written to `place`; otherwise the
/// `Refusal`.
///
/// # Safety
/// Each pointer and length is of bytes the caller wrote; `has_body` zero is
/// an operation without a body; `place` has room for `PLACE_LENGTH` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn verify(
    header: *const u8,
    header_length: usize,
    has_body: u32,
    body: *const u8,
    body_length: usize,
    place: *mut u8,
) -> u32 {
    let header = unsafe { std::slice::from_raw_parts(header, header_length) };
    let body = (has_body != 0).then(|| unsafe { std::slice::from_raw_parts(body, body_length) });
    match verified_place(header, body) {
        Ok(verified) => {
            let place = unsafe { std::slice::from_raw_parts_mut(place, PLACE_LENGTH) };
            place[..32].copy_from_slice(verified.author.as_bytes());
            place[32..64].copy_from_slice(verified.log_id.as_bytes());
            place[64..].copy_from_slice(&u64::from(verified.seq).to_le_bytes());
            0
        }
        Err(refusal) => refusal as u32,
    }
}

fn no_randomness(_: &mut [u8]) -> Result<(), getrandom::Error> {
    Err(getrandom::Error::UNSUPPORTED)
}
getrandom::register_custom_getrandom!(no_randomness);

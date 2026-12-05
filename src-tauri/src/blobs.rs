use std::{fs, io};

use crate::filesystem::FileSystem;

/// Blobs are named after the hash of their bytes, so the same picture is
/// stored once and a hash always means the same picture.
pub fn put(files: &FileSystem, bytes: &[u8]) -> io::Result<String> {
    let hash = blake3::hash(bytes).to_hex().to_string();
    let dir = files.blobs_dir();
    fs::create_dir_all(&dir)?;
    fs::write(dir.join(&hash), bytes)?;
    Ok(hash)
}

fn is_blob_hash(hash: &str) -> bool {
    hash.len() == blake3::OUT_LEN * 2
        && hash
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

pub fn read(files: &FileSystem, hash: &str) -> Option<Vec<u8>> {
    if !is_blob_hash(hash) {
        return None;
    }
    fs::read(files.blobs_dir().join(hash)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_blob_is_read_back_by_its_hash() {
        let (_folder, files) = FileSystem::temporary();
        let hash = put(&files, b"a picture").unwrap();
        assert_eq!(hash, blake3::hash(b"a picture").to_hex().to_string());
        assert_eq!(read(&files, &hash), Some(b"a picture".to_vec()));
    }

    #[test]
    fn an_unknown_hash_reads_nothing() {
        let (_folder, files) = FileSystem::temporary();
        let never_stored = blake3::hash(b"never stored").to_hex().to_string();
        assert_eq!(read(&files, &never_stored), None);
    }

    #[test]
    fn something_that_is_not_a_hash_cannot_name_a_file() {
        let (_folder, files) = FileSystem::temporary();
        std::fs::write(files.profile_path(), "{}").unwrap();
        assert_eq!(read(&files, "../profile.json"), None);
    }
}

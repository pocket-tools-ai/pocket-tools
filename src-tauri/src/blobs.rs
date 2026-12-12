use std::{fmt::Display, io, path::Path, time::Duration};

use iroh_blobs::{
    Hash,
    api::{Store, proto::BlobStatus},
    store::{
        GcConfig,
        fs::{FsStore, options::Options},
    },
};

const GC_INTERVAL: Duration = Duration::from_secs(60 * 60);
// A named tag is what keeps a blob: what a tool stored and the zips of
// installed tools. A tool fetched but not installed has none, so the garbage
// collector frees it.
const TAG_PREFIX: &str = "blob-";

/// The app's blobs: pictures tools store and the zips of installed tools, by
/// the hash of their bytes, so the same picture is kept once and a hash always
/// means the same bytes. Cheap to clone: every clone is the same store.
#[derive(Clone)]
pub struct Blobs {
    store: FsStore,
}

impl Blobs {
    pub async fn open(dir: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut options = Options::new(dir);
        options.gc = Some(GcConfig {
            interval: GC_INTERVAL,
            add_protected: None,
        });
        let store = FsStore::load_with_opts(dir.join("blobs.db"), options)
            .await
            .map_err(io::Error::other)?;
        Ok(Blobs { store })
    }

    /// Keeps the bytes; returns the hash they are shown and shared by.
    pub async fn put(&self, bytes: &[u8]) -> io::Result<String> {
        let hash = blake3::hash(bytes).to_hex().to_string();
        self.store
            .add_bytes(bytes.to_vec())
            .with_named_tag(format!("{TAG_PREFIX}{hash}"))
            .await
            .map_err(io::Error::other)?;
        Ok(hash)
    }

    // Pictures and zips alike: whatever hash names the bytes.
    pub async fn read(&self, hash: impl Display) -> Option<Vec<u8>> {
        let hash: Hash = hash.to_string().parse().ok()?;
        match self.store.status(hash).await.ok()? {
            BlobStatus::Complete { .. } => {}
            _ => return None,
        }
        Some(self.store.get_bytes(hash).await.ok()?.to_vec())
    }

    /// The garbage collector frees it once nothing else keeps it.
    pub async fn forget(&self, hash: impl Display) -> io::Result<()> {
        self.store
            .tags()
            .delete(format!("{TAG_PREFIX}{hash}"))
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }

    pub fn store(&self) -> &Store {
        &self.store
    }
}

#[cfg(test)]
pub(crate) async fn temporary() -> (tempfile::TempDir, Blobs) {
    let folder = tempfile::tempdir().unwrap();
    let blobs = Blobs::open(folder.path()).await.unwrap();
    (folder, blobs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_stored_blob_is_read_back_by_its_hash() {
        let (_folder, blobs) = temporary().await;
        let hash = blobs.put(b"a picture").await.unwrap();
        assert_eq!(hash, blake3::hash(b"a picture").to_hex().to_string());
        assert_eq!(blobs.read(&hash).await, Some(b"a picture".to_vec()));
    }

    #[tokio::test]
    async fn an_unknown_or_malformed_hash_reads_nothing() {
        let (_folder, blobs) = temporary().await;
        let never_stored = blake3::hash(b"never stored").to_hex().to_string();
        assert_eq!(blobs.read(&never_stored).await, None);
        assert_eq!(blobs.read("../credentials.json").await, None);
    }
}

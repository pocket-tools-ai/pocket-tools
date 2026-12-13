use std::{fmt::Display, io, path::Path};

// A named tag is what keeps a zip: those of installed tools. A tool fetched
// but not installed has none, so the garbage collector frees it.
const TAG_PREFIX: &str = "blob-";

/// The app's blobs: the device's one store, which tools' nodes share, and the
/// zips of installed tools in it. Cheap to clone: every clone is the same
/// store.
#[derive(Clone)]
pub struct Blobs {
    blobs: tool_node::Blobs,
}

impl Blobs {
    pub async fn open(dir: &Path) -> io::Result<Self> {
        Ok(Blobs {
            blobs: tool_node::Blobs::open(dir).await?,
        })
    }

    /// The store, as tools' nodes keep and exchange blobs in it.
    pub fn shared(&self) -> &tool_node::Blobs {
        &self.blobs
    }

    /// Keeps the zip; returns the hash it is named by.
    pub async fn put(&self, bytes: &[u8]) -> io::Result<String> {
        let hash = blake3::hash(bytes).to_hex().to_string();
        self.blobs
            .store()
            .add_bytes(bytes.to_vec())
            .with_named_tag(format!("{TAG_PREFIX}{hash}"))
            .await
            .map_err(io::Error::other)?;
        Ok(hash)
    }

    pub async fn read(&self, hash: impl Display) -> Option<Vec<u8>> {
        self.blobs.read(hash).await
    }

    /// The garbage collector frees it once nothing else keeps it.
    pub async fn forget(&self, hash: impl Display) -> io::Result<()> {
        self.blobs
            .store()
            .tags()
            .delete(format!("{TAG_PREFIX}{hash}"))
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }

    pub fn store(&self) -> &iroh_blobs::api::Store {
        self.blobs.store()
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
    async fn a_kept_zip_is_read_back_by_its_hash() {
        let (_folder, blobs) = temporary().await;
        let hash = blobs.put(b"a zip").await.unwrap();
        assert_eq!(hash, blake3::hash(b"a zip").to_hex().to_string());
        assert_eq!(blobs.read(&hash).await, Some(b"a zip".to_vec()));
    }

    #[tokio::test]
    async fn an_unknown_or_malformed_hash_reads_nothing() {
        let (_folder, blobs) = temporary().await;
        let never_stored = blake3::hash(b"never stored").to_hex().to_string();
        assert_eq!(blobs.read(&never_stored).await, None);
        assert_eq!(blobs.read("../credentials.json").await, None);
    }
}

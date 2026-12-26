//! Blobs to and from the relay, each in its verified streaming encoding,
//! which this device makes as it hands one over and checks as it takes one
//! in.

use iroh_blobs::{Hash as IrohHash, protocol::ChunkRanges};
use tool_relay::{BlobRelay, RelayBlob};
use tool_store::MAX_BLOB_BYTES;

use super::{Blobs, blob_hash};

/// Hands the blob to the relay, unless the relay says it keeps it: the
/// relay only keeps a blob under its own hash, so whatever it keeps under
/// that name is this blob.
///
/// An upload that takes too long, or fails, is not the end of it: Supabase's
/// gateway can hang an upload over a connection that another one of the
/// same blob left in a bad state, and the other one may have stored it
/// meanwhile. So the relay is asked again, and only then sent it once more.
pub(crate) async fn upload_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), anyhow::Error> {
    let blob = blob_hash(hash);
    if relay.has(&blob).await? {
        return Ok(());
    }
    let encoded = blobs
        .store()
        .export_bao(hash, ChunkRanges::all())
        .bao_to_vec()
        .await?;
    let timeout = upload_patience(encoded.len());
    let first = tokio::time::timeout(timeout, relay.put(&blob, encoded.clone().into())).await;
    match first {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(error)) => log::warn!("Uploading {blob} failed, trying again: {error}"),
        Err(_) => log::warn!("Uploading {blob} took over {timeout:?}, trying again"),
    }
    if relay.has(&blob).await? {
        return Ok(());
    }
    tokio::time::timeout(timeout, relay.put(&blob, encoded.into()))
        .await
        .map_err(|_| anyhow::anyhow!("the relay took over {timeout:?} to take {blob}"))?
}

/// Long enough for a slow phone connection to send `bytes`, at 64 KiB a
/// second, and for the relay to answer.
fn upload_patience(bytes: usize) -> std::time::Duration {
    std::time::Duration::from_secs(10 + bytes as u64 / (64 * 1024))
}

/// Takes the blob from the relay into `blobs` in one request, which stops
/// at the blob's size if it is larger than any may be, so nobody can fill
/// this device, and checking every chunk against the hash. A size the relay
/// states is nothing but its word, which anyone could have put there: the
/// blob is still asked of others.
pub(crate) async fn download_blob(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    hash: IrohHash,
) -> Result<(), String> {
    let got = relay
        .get(&blob_hash(hash), MAX_BLOB_BYTES)
        .await
        .map_err(|error| error.to_string())?;
    let encoded = match got {
        RelayBlob::Missing => return Err("the relay does not have it".to_string()),
        RelayBlob::TooLarge(size) => return Err(format!("the relay says it weighs {size} bytes")),
        RelayBlob::Encoded(encoded) => encoded,
    };
    blobs
        .store()
        .import_bao_bytes(hash, ChunkRanges::all(), encoded)
        .await
        .map_err(|error| format!("it does not match its hash: {error}"))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tool::BlobHash;
    use tool_relay::testing::MemRelay;

    use super::*;

    /// A relay that counts what a download asks of it.
    #[derive(Default)]
    struct Counted {
        relay: MemRelay,
        blobs_asked_for: AtomicUsize,
    }

    #[async_trait::async_trait]
    impl BlobRelay for Counted {
        async fn get(&self, blob: &BlobHash, max_size: u64) -> Result<RelayBlob, anyhow::Error> {
            self.blobs_asked_for.fetch_add(1, Ordering::SeqCst);
            self.relay.get(blob, max_size).await
        }

        async fn has(&self, blob: &BlobHash) -> Result<bool, anyhow::Error> {
            self.relay.has(blob).await
        }

        async fn put(&self, blob: &BlobHash, encoded: bytes::Bytes) -> Result<(), anyhow::Error> {
            self.relay.put(blob, encoded).await
        }
    }

    async fn store() -> (tempfile::TempDir, Blobs) {
        let folder = tempfile::tempdir().unwrap();
        let blobs = Blobs::open(folder.path()).await.unwrap();
        (folder, blobs)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_blob_comes_from_the_relay_in_one_request() {
        let counted = Counted::default();
        let (_theirs, theirs) = store().await;
        let picture = theirs.put(vec![7u8; 100_000]).await.unwrap();
        upload_blob(&theirs, &counted.relay, picture.hash())
            .await
            .unwrap();

        let (_ours, ours) = store().await;
        assert!(download_blob(&ours, &counted, picture.hash()).await.is_ok());
        assert!(ours.has(picture.hash()).await);
        assert_eq!(counted.blobs_asked_for.load(Ordering::SeqCst), 1);
    }

    /// The size at the front of an encoding is all a device takes of a blob
    /// the relay says is larger than any may be; it is only the relay's
    /// word, so the blob is not given up on.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_blob_the_relay_says_is_over_the_cap_is_asked_of_others() {
        let counted = Counted::default();
        let too_large = MAX_BLOB_BYTES + 1;
        let hash = IrohHash::new(b"a picture someone squats on");
        let only_its_size = too_large.to_le_bytes().to_vec();
        counted
            .relay
            .insert_blob_unchecked(blob_hash(hash), only_its_size.into());

        let (_ours, ours) = store().await;
        let missed = download_blob(&ours, &counted, hash).await;
        assert!(missed.is_err());
        assert!(!ours.has(hash).await);
        assert_eq!(counted.blobs_asked_for.load(Ordering::SeqCst), 1);
    }

    /// A relay cannot pass off more than the size it says: the encoding of
    /// a blob that size is only so long.
    #[tokio::test(flavor = "multi_thread")]
    async fn an_encoding_longer_than_its_size_is_refused() {
        let relay = MemRelay::default();
        let hash = IrohHash::new(b"says little, holds much");
        let mut encoded = 10u64.to_le_bytes().to_vec();
        encoded.extend(vec![0u8; 1_000_000]);
        relay.insert_blob_unchecked(blob_hash(hash), encoded.into());

        let (_ours, ours) = store().await;
        let refused = download_blob(&ours, &relay, hash).await;
        assert!(refused.is_err());
        assert!(!ours.has(hash).await);
    }
}

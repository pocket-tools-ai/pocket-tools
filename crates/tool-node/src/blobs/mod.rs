//! One iroh-blobs store every tool on the device shares. A tool's bundle is a
//! collection there: one blob per file, and the list of names and hashes.

mod fetching;
mod from_peers;
mod needed;
mod relay;
mod retries;
mod serving;
mod sync;
mod tool_blobs;

pub use fetching::fetch_bundle_from_relay;
pub use tool_blobs::{ShownBlob, ToolBlobs};

use std::{
    collections::{BTreeMap, HashSet},
    io,
    path::Path,
    time::Duration,
};

use futures::TryStreamExt;

use iroh_blobs::{
    Hash, HashAndFormat,
    api::{Store, TempTag, proto::BlobStatus},
    format::collection::Collection,
    hashseq::HashSeq,
    store::{
        GcConfig,
        fs::{FsStore, options::Options},
    },
};
use tool::{
    BlobHash, BundleHash, MANIFEST_PATH, Manifest, NetworkId, PreferredLanguages, ToolBundle,
    ToolTexts, translation_path, ui_path,
};

use crate::ToolNodeError;

const GC_INTERVAL: Duration = Duration::from_secs(60 * 60);

pub trait NamesBlob {
    fn blob_bytes(&self) -> [u8; 32];
}

impl NamesBlob for BlobHash {
    fn blob_bytes(&self) -> [u8; 32] {
        *self.as_bytes()
    }
}

impl NamesBlob for BundleHash {
    fn blob_bytes(&self) -> [u8; 32] {
        *self.as_bytes()
    }
}

impl NamesBlob for Hash {
    fn blob_bytes(&self) -> [u8; 32] {
        *self.as_bytes()
    }
}

pub(crate) fn iroh_hash(hash: impl NamesBlob) -> Hash {
    Hash::from_bytes(hash.blob_bytes())
}

pub(crate) fn blob_hash(hash: Hash) -> BlobHash {
    BlobHash::from(*hash.as_bytes())
}

/// A blob is kept only while a tag names it: the garbage collector frees the rest.
fn network_prefix(network_id: NetworkId) -> String {
    format!("tool/{network_id}/")
}

fn needed_prefix(network_id: NetworkId) -> String {
    format!("{}needed/", network_prefix(network_id))
}

fn running_prefix(network_id: NetworkId) -> String {
    format!("{}running/", network_prefix(network_id))
}

#[derive(Clone)]
pub struct Blobs {
    store: FsStore,
}

impl Blobs {
    pub async fn open(dir: &Path) -> io::Result<Self> {
        Self::open_with_gc_interval(dir, GC_INTERVAL).await
    }

    pub(crate) async fn open_with_gc_interval(dir: &Path, interval: Duration) -> io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut options = Options::new(dir);
        options.gc = Some(GcConfig {
            interval,
            add_protected: None,
        });
        let store = FsStore::load_with_opts(dir.join("blobs.db"), options)
            .await
            .map_err(io::Error::other)?;
        Ok(Blobs { store })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Until then the app being killed loses what was stored, even if something
    /// already names it.
    pub async fn flush_to_disk(&self) -> io::Result<()> {
        self.store.sync_db().await.map_err(io::Error::other)
    }

    /// Kept only while the tag is held.
    pub async fn put(&self, bytes: Vec<u8>) -> io::Result<TempTag> {
        self.store
            .add_bytes(bytes)
            .temp_tag()
            .await
            .map_err(io::Error::other)
    }

    pub async fn has(&self, hash: impl NamesBlob) -> bool {
        matches!(
            self.store.status(iroh_hash(hash)).await,
            Ok(BlobStatus::Complete { .. })
        )
    }

    pub async fn read(&self, hash: &BlobHash) -> Option<Vec<u8>> {
        if !self.has(*hash).await {
            return None;
        }
        Some(self.store.get_bytes(iroh_hash(*hash)).await.ok()?.to_vec())
    }

    pub(crate) async fn has_all(&self, blobs: &[BlobHash]) -> Result<(), ToolNodeError> {
        for blob in blobs {
            if !self.has(*blob).await {
                return Err(ToolNodeError::BlobNotHere(*blob));
            }
        }
        Ok(())
    }

    async fn tag(&self, name: String, content: HashAndFormat) -> io::Result<()> {
        self.store
            .tags()
            .set(name, content)
            .await
            .map_err(io::Error::other)
    }

    /// `needed` may not have arrived yet. The bundle the tool runs is kept apart.
    pub(crate) async fn keep_only_needed_blobs(
        &self,
        network_id: NetworkId,
        mut needed: HashSet<Hash>,
    ) -> io::Result<()> {
        let prefix = needed_prefix(network_id);
        let tags = self.store.tags();
        let kept = tags.list_prefix(&prefix).await.map_err(io::Error::other)?;
        let kept: Vec<_> = kept.try_collect().await.map_err(io::Error::other)?;
        for kept in kept {
            if !needed.remove(&kept.hash) {
                tags.delete(kept.name).await.map_err(io::Error::other)?;
            }
        }
        for hash in needed {
            self.tag(format!("{prefix}{hash}"), hash.into()).await?;
        }
        Ok(())
    }

    /// In place of those it kept before: a tool can run from more than one, as
    /// its author's version and a person's changes to it.
    pub async fn keep_running_bundles(
        &self,
        network_id: NetworkId,
        bundles: &[BundleHash],
    ) -> io::Result<()> {
        let running: HashSet<Hash> = bundles.iter().map(|bundle| iroh_hash(*bundle)).collect();
        let prefix = running_prefix(network_id);
        for bundle in &running {
            let name = format!("{prefix}{bundle}");
            self.tag(name, HashAndFormat::hash_seq(*bundle)).await?;
        }
        let tags = self.store.tags();
        let kept = tags.list_prefix(&prefix).await.map_err(io::Error::other)?;
        let kept: Vec<_> = kept.try_collect().await.map_err(io::Error::other)?;
        for kept in kept {
            if !running.contains(&kept.hash) {
                tags.delete(kept.name).await.map_err(io::Error::other)?;
            }
        }
        Ok(())
    }

    pub async fn forget_network(&self, network_id: NetworkId) -> io::Result<()> {
        self.store
            .tags()
            .delete_prefix(network_prefix(network_id))
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }

    /// For a device that only looks at a tool: its node fetches them from the
    /// relay again the next time it opens.
    pub async fn release_needed_blobs(&self, network_id: NetworkId) -> io::Result<()> {
        self.store
            .tags()
            .delete_prefix(needed_prefix(network_id))
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }

    pub async fn put_bundle(&self, bundle: &ToolBundle) -> io::Result<(BundleHash, TempTag)> {
        let mut collection = Collection::default();
        let mut kept = Vec::new();
        for (path, contents) in bundle.files() {
            let file = self.put(contents.clone()).await?;
            collection.push(path.clone(), file.hash());
            kept.push(file);
        }
        let root = collection
            .store(&self.store)
            .await
            .map_err(io::Error::other)?;
        let hash = BundleHash::from(*root.hash().as_bytes());
        debug_assert_eq!(hash, bundle.hash());
        Ok((hash, root))
    }

    /// None until the bundle's list is on this device.
    pub async fn bundle_files(&self, bundle: BundleHash) -> Option<Collection> {
        let root = iroh_hash(bundle);
        if !self.has(bundle).await {
            return None;
        }
        Collection::load(root, self.store()).await.ok()
    }

    /// None until all of it is on this device.
    pub async fn read_bundle(&self, bundle: BundleHash) -> io::Result<Option<ToolBundle>> {
        let Some(collection) = self.bundle_files(bundle).await else {
            return Ok(None);
        };
        let mut files = BTreeMap::new();
        for (path, hash) in collection {
            if !self.has(hash).await {
                return Ok(None);
            }
            let contents = self.store.get_bytes(hash).await.map_err(io::Error::other)?;
            files.insert(path, contents.to_vec());
        }
        ToolBundle::new(files).map(Some).map_err(io::Error::other)
    }

    pub async fn ui_file(&self, bundle: BundleHash, path: &str) -> Option<Vec<u8>> {
        self.bundle_file(bundle, &ui_path(path)).await
    }

    /// Only its name and icon, if this app can't read the rest.
    pub async fn manifest(&self, bundle: BundleHash) -> Option<Manifest> {
        let manifest = self.bundle_file(bundle, MANIFEST_PATH).await?;
        serde_json::from_slice(&manifest)
            .ok()
            .or_else(|| Manifest::name_and_icon_in(&manifest))
    }

    pub async fn texts_for(
        &self,
        bundle: BundleHash,
        preferred: &PreferredLanguages,
    ) -> Option<ToolTexts> {
        let manifest = self.manifest(bundle).await?;
        let translation = match manifest.language_for(preferred) {
            Some(language) => self.bundle_file(bundle, &translation_path(language)).await,
            None => None,
        };
        let translation = translation.and_then(|json| serde_json::from_slice(&json).ok());
        Some(ToolTexts::new(&manifest, preferred, translation))
    }

    pub async fn icon(&self, bundle: BundleHash) -> Option<Vec<u8>> {
        let manifest = self.manifest(bundle).await?;
        self.bundle_file(bundle, &manifest.icon).await
    }

    async fn bundle_file(&self, bundle: BundleHash, path: &str) -> Option<Vec<u8>> {
        let collection = self.bundle_files(bundle).await?;
        let (_, hash) = collection.iter().find(|(name, _)| name == path)?;
        self.read(&blob_hash(*hash)).await
    }

    /// Only the list's own hash until the list is on this device.
    pub(crate) async fn bundle_blobs(&self, bundle: BundleHash) -> Vec<Hash> {
        let root = iroh_hash(bundle);
        let mut blobs = vec![root];
        let Ok(links) = self.store.get_bytes(root).await else {
            return blobs;
        };
        if let Ok(links) = HashSeq::try_from(links) {
            blobs.extend(links.iter());
        }
        blobs
    }
}

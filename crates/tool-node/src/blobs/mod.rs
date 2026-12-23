//! The device's blobs: the bytes operations name, by the BLAKE3 hash of
//! those bytes, in one iroh-blobs store every tool shares. A tool's bundle is
//! a collection there: one blob per file, and the list of names and hashes.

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
use tool::{BlobHash, BundleHash, MANIFEST_PATH, Manifest, NetworkId, ToolBundle, ui_path};

use crate::ToolNodeError;

const GC_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Any hash that names blobs, as iroh-blobs knows it.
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

/// A named tag is what keeps a blob: one per tool for each blob it needs,
/// and one for each bundle it runs from. What nothing keeps, the garbage
/// collector frees.
fn tool_prefix(network: NetworkId) -> String {
    format!("tool/{network}/")
}

fn needed_prefix(network: NetworkId) -> String {
    format!("{}needed/", tool_prefix(network))
}

fn running_prefix(network: NetworkId) -> String {
    format!("{}running/", tool_prefix(network))
}

/// Cheap to clone: every clone is the same store.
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

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Writes to disk what the store holds so far: until then the app being
    /// killed loses it, whatever already names it.
    pub async fn persist(&self) -> io::Result<()> {
        self.store.sync_db().await.map_err(io::Error::other)
    }

    /// Keeps the bytes for as long as the tag it gives is held.
    pub async fn put(&self, bytes: Vec<u8>) -> io::Result<TempTag> {
        self.store
            .add_bytes(bytes)
            .temp_tag()
            .await
            .map_err(io::Error::other)
    }

    /// Whether the whole blob is on this device.
    pub async fn has(&self, hash: impl NamesBlob) -> bool {
        matches!(
            self.store.status(iroh_hash(hash)).await,
            Ok(BlobStatus::Complete { .. })
        )
    }

    /// The whole blob, if it is on this device.
    pub async fn read(&self, hash: &BlobHash) -> Option<Vec<u8>> {
        if !self.has(*hash).await {
            return None;
        }
        Some(self.store.get_bytes(iroh_hash(*hash)).await.ok()?.to_vec())
    }

    /// Refused unless every one of the blobs is on this device.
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

    /// Keeps exactly the blobs the tool needs, here or still to come, and
    /// lets go of what it kept before and needs no more. The bundle it runs
    /// is kept apart, and stays.
    pub(crate) async fn keep_only(
        &self,
        network: NetworkId,
        mut needed: HashSet<Hash>,
    ) -> io::Result<()> {
        let prefix = needed_prefix(network);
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

    /// Keeps the bundles the tool runs from, whatever names them, instead of
    /// those it did: its author's version, and what this device's person has
    /// of their own.
    pub async fn keep_running(&self, network: NetworkId, bundles: &[BundleHash]) -> io::Result<()> {
        let running: HashSet<Hash> = bundles.iter().map(|bundle| iroh_hash(*bundle)).collect();
        let prefix = running_prefix(network);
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

    /// Lets go of everything the tool kept: the blobs it needs and the
    /// bundle it runs. The garbage collector frees what nothing else keeps.
    pub async fn forget_tool(&self, network: NetworkId) -> io::Result<()> {
        self.store
            .tags()
            .delete_prefix(tool_prefix(network))
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }

    /// Lets go of the blobs the tool needs, keeping the bundle it runs: for
    /// a device that only looks at a tool, which fetches them from the
    /// relay again the next time its node opens. The garbage collector
    /// frees what nothing else keeps.
    pub async fn forget_needed(&self, network: NetworkId) -> io::Result<()> {
        self.store
            .tags()
            .delete_prefix(needed_prefix(network))
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }

    /// Stores the bundle's files as a collection, each file a blob; gives
    /// its hash and the tag that keeps it until something names it.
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

    /// The names and hashes the bundle's collection lists, once its list is
    /// on this device.
    pub async fn bundle_files(&self, bundle: BundleHash) -> Option<Collection> {
        let root = iroh_hash(bundle);
        if !self.has(bundle).await {
            return None;
        }
        Collection::load(root, self.store()).await.ok()
    }

    /// The bundle, once all of it is on this device.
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

    /// One of the files the tool's page is made of, by its path there,
    /// without reading the rest of the bundle.
    pub async fn ui_file(&self, bundle: BundleHash, path: &str) -> Option<Vec<u8>> {
        self.bundle_file(bundle, &ui_path(path)).await
    }

    /// The bundle's manifest, without reading the rest.
    pub async fn manifest(&self, bundle: BundleHash) -> Option<Manifest> {
        serde_json::from_slice(&self.bundle_file(bundle, MANIFEST_PATH).await?).ok()
    }

    /// The icon the bundle's manifest names, without reading the rest.
    pub async fn icon(&self, bundle: BundleHash) -> Option<Vec<u8>> {
        let manifest = self.manifest(bundle).await?;
        self.bundle_file(bundle, &manifest.icon).await
    }

    async fn bundle_file(&self, bundle: BundleHash, path: &str) -> Option<Vec<u8>> {
        let collection = self.bundle_files(bundle).await?;
        let (_, hash) = collection.iter().find(|(name, _)| name == path)?;
        self.read(&blob_hash(*hash)).await
    }

    /// Every blob of the bundle this device has: its list, the names in it
    /// and each file. What it lacks of the list itself, it can't know yet.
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

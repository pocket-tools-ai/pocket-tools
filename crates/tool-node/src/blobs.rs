//! The device's blobs: the bytes operations name, by the BLAKE3 hash of
//! those bytes, in one iroh-blobs store every tool shares. A tool's bundle is
//! a collection there: one blob per file, and the list of names and hashes.

use std::{collections::BTreeMap, fmt::Display, io, path::Path, time::Duration};

use iroh_blobs::{
    BlobFormat, Hash, HashAndFormat,
    api::{Store, TempTag, proto::BlobStatus},
    format::collection::Collection,
    hashseq::HashSeq,
    store::{
        GcConfig,
        fs::{FsStore, options::Options},
    },
};
use tool::{BlobHash, BundleHash, NetworkId, ToolBundle};

/// What one blob may weigh: what Dash Chat's mailboxes take, and what a
/// device fetches from anyone.
pub const MAX_BLOB_BYTES: u64 = dashchat_utils::blob_sync::MAX_BLOB_BYTES;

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

/// A named tag is what keeps a blob: one per tool and operation that names
/// it, and one for the bundle each tool runs. What nothing keeps, the
/// garbage collector frees.
fn tool_prefix(network: NetworkId) -> String {
    format!("tool/{network}/")
}

pub(crate) fn op_tag(network: NetworkId, op: &str, blob: BlobHash) -> String {
    format!("{}op/{op}/{blob}", tool_prefix(network))
}

fn running_tag(network: NetworkId) -> String {
    format!("{}running", tool_prefix(network))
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

    pub async fn size(&self, hash: impl NamesBlob) -> Option<u64> {
        match self.store.status(iroh_hash(hash)).await {
            Ok(BlobStatus::Complete { size }) => Some(size),
            _ => None,
        }
    }

    /// The whole blob, if it is on this device. Anything but a hash names
    /// nothing.
    pub async fn read(&self, hash: impl Display) -> Option<Vec<u8>> {
        let hash: BlobHash = hash.to_string().parse().ok()?;
        if !self.has(hash).await {
            return None;
        }
        Some(self.store.get_bytes(iroh_hash(hash)).await.ok()?.to_vec())
    }

    pub(crate) async fn tag(&self, name: String, content: HashAndFormat) -> io::Result<()> {
        self.store
            .tags()
            .set(name, content)
            .await
            .map_err(io::Error::other)
    }

    pub(crate) async fn untag(&self, name: String) -> io::Result<()> {
        self.store
            .tags()
            .delete(name)
            .await
            .map_err(io::Error::other)?;
        Ok(())
    }

    /// Keeps the bundle the tool runs, whatever names it.
    pub async fn keep_running(&self, network: NetworkId, bundle: BundleHash) -> io::Result<()> {
        self.tag(
            running_tag(network),
            HashAndFormat::hash_seq(iroh_hash(bundle)),
        )
        .await
    }

    /// Lets go of everything the tool kept: its operations' blobs and its
    /// bundles. The garbage collector frees what nothing else keeps.
    pub async fn forget_tool(&self, network: NetworkId) -> io::Result<()> {
        self.store
            .tags()
            .delete_prefix(tool_prefix(network))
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
        debug_assert_eq!(hash, bundle_hash(bundle));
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

    /// One file of the bundle, without reading the rest.
    pub async fn bundle_file(&self, bundle: BundleHash, path: &str) -> Option<Vec<u8>> {
        let collection = self.bundle_files(bundle).await?;
        let (_, hash) = collection.iter().find(|(name, _)| name == path)?;
        self.read(blob_hash(*hash)).await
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

/// The hash of the collection the bundle's files make, as the store would
/// give it: what versions and links name a bundle by.
pub fn bundle_hash(bundle: &ToolBundle) -> BundleHash {
    let collection: Collection = bundle
        .files()
        .iter()
        .map(|(path, contents)| (path.clone(), Hash::new(contents)))
        .collect();
    let root = collection
        .to_blobs()
        .last()
        .expect("a collection always has its root");
    BundleHash::from(*Hash::new(&root).as_bytes())
}

/// A collection's root is a hash sequence.
pub(crate) fn collection_root(bundle: BundleHash) -> HashAndFormat {
    HashAndFormat {
        hash: iroh_hash(bundle),
        format: BlobFormat::HashSeq,
    }
}

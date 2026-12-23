//! The device's blobs: the bytes operations name, by the BLAKE3 hash of
//! those bytes, in one iroh-blobs store every tool shares. A tool's bundle is
//! a collection there whose parts are collections too: one blob per file,
//! and a list of names and hashes for each part and for the whole.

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
    BlobHash, BundleEntry, BundleHash, McpHash, NetworkId, ToolBundle, ToolParts, ViewHash,
    in_its_collection, is_a_collection,
};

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

impl NamesBlob for ViewHash {
    fn blob_bytes(&self) -> [u8; 32] {
        *self.as_bytes()
    }
}

impl NamesBlob for McpHash {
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

/// What a bundle's own collection calls each part.
const RULES: &str = "rules";
const VIEW: &str = "view";
const MCP: &str = "mcp";

/// A named tag is what keeps a blob: one per tool for each blob it needs,
/// and one for each collection of the bundles it runs from. What nothing
/// keeps, the garbage collector frees.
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
    /// those it did. Refused unless the list of each is on this device:
    /// without it, its parts would go unkept.
    pub async fn keep_running(&self, network: NetworkId, bundles: &[BundleHash]) -> io::Result<()> {
        let prefix = running_prefix(network);
        // A tag keeps a collection and the files it names, but not what a
        // collection it names does.
        let mut running = HashSet::new();
        for bundle in bundles {
            let parts = self.collections_in(*bundle).await.ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "the bundle is not on this device")
            })?;
            running.insert(iroh_hash(*bundle));
            running.extend(parts);
        }
        for collection in &running {
            let name = format!("{prefix}{collection}");
            self.tag(name, HashAndFormat::hash_seq(*collection)).await?;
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

    /// Stores the bundle, each file a blob and each part a collection of
    /// them; gives its hash and the tags that keep it until something names
    /// it.
    pub async fn put_bundle(&self, bundle: &ToolBundle) -> io::Result<(BundleHash, Vec<TempTag>)> {
        let mut root = Collection::default();
        let mut kept = Vec::new();
        for (name, entry) in bundle.entries() {
            let stored = match entry {
                BundleEntry::File(contents) => self.put(contents.to_vec()).await?,
                BundleEntry::Collection(files) => {
                    let mut collection = Collection::default();
                    let mut files_kept = Vec::new();
                    for (path, contents) in files {
                        let file = self.put(contents.to_vec()).await?;
                        collection.push(path.to_string(), file.hash());
                        files_kept.push(file);
                    }
                    // Its own tag keeps its files from here on.
                    self.put_collection(collection).await?
                }
            };
            root.push(name.to_string(), stored.hash());
            kept.push(stored);
        }
        let root = self.put_collection(root).await?;
        let hash = BundleHash::from(*root.hash().as_bytes());
        debug_assert_eq!(hash, bundle.hash());
        kept.push(root);
        Ok((hash, kept))
    }

    async fn put_collection(&self, collection: Collection) -> io::Result<TempTag> {
        collection
            .store(&self.store)
            .await
            .map_err(io::Error::other)
    }

    /// The bundle with another view or mcp in the place of its own, each a
    /// collection this device has: its hash, and what keeps it until
    /// something names it. Nothing if the bundle's list is not here.
    pub async fn bundle_with(
        &self,
        bundle: BundleHash,
        view: Option<ViewHash>,
        mcp: Option<McpHash>,
    ) -> io::Result<Option<(BundleHash, TempTag)>> {
        let Some(root) = self.collection(iroh_hash(bundle)).await else {
            return Ok(None);
        };
        let root: Collection = root
            .into_iter()
            .map(|(name, hash)| {
                let other = match name.as_str() {
                    VIEW => view.map(iroh_hash),
                    MCP => mcp.map(iroh_hash),
                    _ => None,
                };
                (name, other.unwrap_or(hash))
            })
            .collect();
        let hash = collection_hash(&root);
        // It usually is: a tool runs the same bundle each time it is asked.
        let kept = if self.has(hash).await {
            let known = HashAndFormat::hash_seq(hash);
            let tagged = self.store.tags().temp_tag(known).await;
            tagged.map_err(io::Error::other)?
        } else {
            self.put_collection(root).await?
        };
        Ok(Some((BundleHash::from(*hash.as_bytes()), kept)))
    }

    /// The parts the bundle is made of, once its list is on this device.
    pub async fn bundle_parts(&self, bundle: BundleHash) -> Option<ToolParts> {
        let root = self.collection(iroh_hash(bundle)).await?;
        Some(ToolParts {
            rules: (*named(&root, RULES)?.as_bytes()).into(),
            view: (*named(&root, VIEW)?.as_bytes()).into(),
            mcp: (*named(&root, MCP)?.as_bytes()).into(),
        })
    }

    /// The names and hashes a collection lists, once both its lists are on
    /// this device.
    async fn collection(&self, hash: Hash) -> Option<Collection> {
        if !self.has(hash).await {
            return None;
        }
        Collection::load(hash, self.store()).await.ok()
    }

    /// The collections the bundle names, once its own list is on this
    /// device.
    async fn collections_in(&self, bundle: BundleHash) -> Option<Vec<Hash>> {
        let root = self.collection(iroh_hash(bundle)).await?;
        let collections = root.into_iter().filter(|(name, _)| is_a_collection(name));
        Some(collections.map(|(_, hash)| hash).collect())
    }

    /// Every file of the bundle by its path, with its hash, once the lists
    /// of all its parts are on this device.
    pub async fn bundle_files(&self, bundle: BundleHash) -> Option<BTreeMap<String, Hash>> {
        let mut files = BTreeMap::new();
        for (name, hash) in self.collection(iroh_hash(bundle)).await? {
            if !is_a_collection(&name) {
                files.insert(name, hash);
                continue;
            }
            for (path, hash) in self.collection(hash).await? {
                files.insert(format!("{name}/{path}"), hash);
            }
        }
        Some(files)
    }

    /// The bundle, once all of it is on this device.
    pub async fn read_bundle(&self, bundle: BundleHash) -> io::Result<Option<ToolBundle>> {
        let Some(listed) = self.bundle_files(bundle).await else {
            return Ok(None);
        };
        let mut files = BTreeMap::new();
        for (path, hash) in listed {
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
        let mut collection = self.collection(iroh_hash(bundle)).await?;
        let mut path = path;
        if let Some((name, inside)) = in_its_collection(path) {
            collection = self.collection(named(&collection, name)?).await?;
            path = inside;
        }
        self.read(&blob_hash(named(&collection, path)?)).await
    }

    /// Every blob of the bundle this device knows of: its list and each of
    /// its parts', the names in them and each file. What it lacks of a
    /// list itself, it can't know yet.
    pub(crate) async fn bundle_blobs(&self, bundle: BundleHash) -> Vec<Hash> {
        let mut blobs = self.with_what_it_lists(iroh_hash(bundle)).await;
        for collection in self.collections_in(bundle).await.unwrap_or_default() {
            blobs.extend(self.with_what_it_lists(collection).await);
        }
        blobs
    }

    async fn with_what_it_lists(&self, collection: Hash) -> Vec<Hash> {
        let mut blobs = vec![collection];
        if self.has(collection).await
            && let Ok(links) = self.store.get_bytes(collection).await
            && let Ok(links) = HashSeq::try_from(links)
        {
            blobs.extend(links.iter());
        }
        blobs
    }
}

fn collection_hash(collection: &Collection) -> Hash {
    let root = collection.to_blobs().last();
    Hash::new(root.expect("a collection always has its root"))
}

fn named(collection: &Collection, name: &str) -> Option<Hash> {
    let (_, hash) = collection.iter().find(|(named, _)| named == name)?;
    Some(*hash)
}

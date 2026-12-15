//! What this node wants and fetches: the blobs named by the operations it
//! has, from the relay, from the operation's author and from others in the
//! network, again and again until they are here.

use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};

use futures::{StreamExt, TryStreamExt};
use iroh::endpoint::Connection;
use iroh_blobs::{Hash, hashseq::HashSeq};
use tool::{BlobHash, BundleHash, ToolBundle, TopicId};

use super::{MAX_BLOB_BYTES, blob_hash, iroh_hash, sync::BlobSync};
use crate::{
    Blobs,
    relay::{BlobRelay, Missed, download_blob},
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const FETCH_TIMEOUT: Duration = Duration::from_secs(60);
const FIRST_RETRY: Duration = Duration::from_secs(2);
const LAST_RETRY: Duration = Duration::from_secs(30);
/// Each may weigh as much as a blob may, all in memory until it is checked.
const FILES_FETCHED_AT_ONCE: usize = 6;
/// A blob still missing is tried again at least this often.
const PASS_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// The bytes themselves.
    Raw,
    /// A bundle: the collection and every file in it.
    Bundle,
}

/// Someone who may have a blob.
enum Provider {
    Relay(Arc<dyn BlobRelay>),
    Peer(p2panda::NodeId),
}

/// Someone who may have a blob, reached.
enum Source {
    Relay(Arc<dyn BlobRelay>),
    Peer(Connection),
}

pub(super) struct Wanted {
    shape: Shape,
    topic: TopicId,
    author: String,
    next_try: Instant,
    wait: Duration,
}

impl BlobSync {
    /// Wants every blob the operations on this device name, that it may
    /// need: all of them in the tool's own topics; in its versions, the
    /// newest version's bundle, and the bundles of change requests if this
    /// device is the tool's author or asked for them.
    pub fn want_what_is_named(&self) {
        if let Ok(ops) = self.store.operations.ops_naming_blobs() {
            for (topic, op) in ops {
                self.want(&op.hash, topic, &op.author, &op.blobs, Shape::Raw);
            }
        }
        let Ok(naming_bundles) = self.store.versions.naming_bundles() else {
            return;
        };
        let tools_author = self.store.tool().genesis().map(|g| g.author.clone());
        let published = self.store.versions.published().ok();
        let newest = published.as_ref().and_then(|versions| versions.last());
        let versions_topic = self.store.versions_topic_id();
        for named in naming_bundles {
            let wanted = if named.is_a_version {
                newest.is_some_and(|newest| newest.hash == named.hash)
            } else {
                named.author == self.me || tools_author.as_deref() == Some(self.me.as_str())
            };
            let bundle = [BlobHash::from(*named.bundle.as_bytes())];
            if wanted {
                self.want(
                    &named.hash,
                    versions_topic,
                    &named.author,
                    &bundle,
                    Shape::Bundle,
                );
            } else {
                // Earlier bundles go once nothing else keeps them: the
                // app keeps the one the tool runs.
                let this = self.clone();
                tokio::spawn(async move { this.let_go(&named.hash, &bundle).await });
            }
        }
    }

    fn want(&self, op: &str, topic: TopicId, author: &str, blobs: &[BlobHash], shape: Shape) {
        let mut added = false;
        {
            let mut state = self.state();
            for blob in blobs {
                let hash = iroh_hash(*blob);
                if state.wanted.contains_key(&hash) {
                    continue;
                }
                state.wanted.insert(
                    hash,
                    Wanted {
                        shape,
                        topic,
                        author: author.to_string(),
                        next_try: Instant::now(),
                        wait: FIRST_RETRY,
                    },
                );
                added = true;
            }
        }
        // Kept before they are fetched, so what half arrived is kept too.
        let this = self.clone();
        let (op, blobs) = (op.to_string(), blobs.to_vec());
        tokio::spawn(async move { this.keep_named(&op, shape == Shape::Bundle, &blobs).await });
        if added {
            self.want_more.notify_one();
        }
    }

    /// Wants the blobs an operation just received names.
    pub fn received(&self, topic: TopicId, op: &tool::Op) {
        if op.blobs.is_empty() {
            return;
        }
        // Versions and change requests wait until they are validated:
        // whether their bundle is wanted depends on what else is there.
        if topic == self.store.versions_topic_id() {
            self.want_what_is_named();
            return;
        }
        self.want(&op.hash, topic, &op.author, &op.blobs, Shape::Raw);
    }

    /// Fetches what is wanted, again and again until it is here.
    pub async fn fetch_wanted(self) {
        loop {
            let due: Vec<(Hash, Shape, TopicId, String)> = {
                let now = Instant::now();
                let state = self.state();
                state
                    .wanted
                    .iter()
                    .filter(|(_, wanted)| wanted.next_try <= now)
                    .map(|(hash, w)| (*hash, w.shape, w.topic, w.author.clone()))
                    .collect()
            };
            for (hash, shape, topic, author) in due {
                let fetched = match shape {
                    Shape::Raw => self.fetch(&[hash], topic, &author).await,
                    Shape::Bundle => self.fetch_bundle(hash, topic, &author).await,
                };
                let mut state = self.state();
                match fetched {
                    Ok(()) | Err(Missed::TooLarge(_)) => {
                        if let Err(Missed::TooLarge(size)) = fetched {
                            log::warn!("Refused blob {hash}: it weighs {size} bytes");
                        }
                        state.wanted.remove(&hash);
                    }
                    Err(Missed::Failed(reason)) => {
                        if let Some(wanted) = state.wanted.get_mut(&hash) {
                            if wanted.wait < LAST_RETRY && wanted.wait * 2 >= LAST_RETRY {
                                log::warn!("Blob {hash} is still missing: {reason}");
                            }
                            wanted.next_try = Instant::now() + wanted.wait;
                            wanted.wait = (wanted.wait * 2).min(LAST_RETRY);
                        }
                    }
                }
            }
            let _ = tokio::time::timeout(PASS_INTERVAL, self.want_more.notified()).await;
        }
    }

    /// Those who may have a blob of the topic: the relay first, then the
    /// author of the operation that names it, then everyone else who wrote
    /// there.
    fn providers(&self, topic: TopicId, author: &str) -> Vec<Provider> {
        let mut peers = vec![author.to_string()];
        if let Ok(authors) = self.store.authors(&topic) {
            peers.extend(authors);
        }
        let mut seen = HashSet::new();
        let peers = peers
            .into_iter()
            .filter(|peer| *peer != self.me && seen.insert(peer.clone()))
            .filter_map(|peer| peer.parse().ok())
            .map(Provider::Peer);
        self.relay
            .clone()
            .map(Provider::Relay)
            .into_iter()
            .chain(peers)
            .collect()
    }

    async fn reach(&self, provider: Provider) -> Option<Source> {
        match provider {
            Provider::Relay(relay) => Some(Source::Relay(relay)),
            Provider::Peer(peer) => {
                let dialing = self.endpoint.connect(peer, iroh_blobs::ALPN);
                let connection = tokio::time::timeout(CONNECT_TIMEOUT, dialing)
                    .await
                    .ok()?
                    .ok()?;
                Some(Source::Peer(connection))
            }
        }
    }

    /// Fetches the blobs this device lacks, in order, from whoever has them,
    /// from each for as long as it serves them.
    async fn fetch(&self, hashes: &[Hash], topic: TopicId, author: &str) -> Result<(), Missed> {
        let mut missing = Vec::new();
        for hash in hashes {
            if !self.blobs.has(*hash).await {
                missing.push(*hash);
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        let mut missed = Missed::Failed("nobody who has it could be reached".to_string());
        for provider in self.providers(topic, author) {
            let Some(source) = self.reach(provider).await else {
                continue;
            };
            while let Some(hash) = missing.first().copied() {
                let fetched = match &source {
                    Source::Relay(relay) => download_blob(&self.blobs, relay.as_ref(), hash).await,
                    Source::Peer(connection) => {
                        fetch_capped(&self.blobs, connection.clone(), hash).await
                    }
                };
                match fetched {
                    Ok(()) => {
                        let _ = self.arrived.send(blob_hash(hash));
                        missing.remove(0);
                    }
                    Err(Missed::TooLarge(size)) => return Err(Missed::TooLarge(size)),
                    Err(failed) => {
                        missed = failed;
                        break;
                    }
                }
            }
            if missing.is_empty() {
                return Ok(());
            }
        }
        Err(missed)
    }

    /// The bundle's list first, then whichever of its files this device
    /// lacks: those that did not change since a bundle it has, it has.
    async fn fetch_bundle(&self, root: Hash, topic: TopicId, author: &str) -> Result<(), Missed> {
        self.fetch(&[root], topic, author).await?;
        let links = links(&self.blobs, root).await?;
        self.state().in_bundles.insert(root);
        let fetched = self.fetch(&links, topic, author).await;
        // Whatever of it arrived is served, the rest once it does.
        for link in links {
            if self.blobs.has(link).await {
                self.state().in_bundles.insert(link);
            }
        }
        fetched
    }
}

/// Fetches the blob over the connection into `blobs`, asking its size first,
/// so nobody can fill this device.
async fn fetch_capped(blobs: &Blobs, connection: Connection, hash: Hash) -> Result<(), Missed> {
    let failed = |error: String| Missed::Failed(error);
    let (size, _) = iroh_blobs::get::request::get_verified_size(&connection, &hash)
        .await
        .map_err(|error| failed(error.to_string()))?;
    if size > MAX_BLOB_BYTES {
        return Err(Missed::TooLarge(size));
    }
    let fetching = blobs.store().remote().fetch(connection, hash);
    tokio::time::timeout(FETCH_TIMEOUT, fetching.complete())
        .await
        .map_err(|_| failed("it took too long".to_string()))?
        .map_err(|error| failed(error.to_string()))?;
    Ok(())
}

/// The bundle a link names, fetched from the relay: its list, then the
/// files this device lacks, a few at a time.
pub async fn fetch_bundle_from_relay(
    blobs: &Blobs,
    relay: &dyn BlobRelay,
    bundle: BundleHash,
) -> Result<ToolBundle, String> {
    let root = iroh_hash(bundle);
    let missed = |missed: Missed| match missed {
        Missed::TooLarge(size) => format!("a blob of it weighs {size} bytes"),
        Missed::Failed(reason) => reason,
    };
    if !blobs.has(root).await {
        download_blob(blobs, relay, root).await.map_err(missed)?;
    }
    // Files with the same contents are one blob, fetched once.
    let files: HashSet<Hash> = links(blobs, root)
        .await
        .map_err(missed)?
        .into_iter()
        .collect();
    futures::stream::iter(files)
        .map(|file| async move {
            if blobs.has(file).await {
                return Ok(());
            }
            download_blob(blobs, relay, file).await
        })
        .buffer_unordered(FILES_FETCHED_AT_ONCE)
        .try_collect::<()>()
        .await
        .map_err(missed)?;
    blobs
        .read_bundle(bundle)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "it is not a bundle".to_string())
}

/// What a bundle's list names: the blob with the names in it, then each
/// file.
async fn links(blobs: &Blobs, root: Hash) -> Result<Vec<Hash>, Missed> {
    let links = blobs
        .store()
        .get_bytes(root)
        .await
        .map_err(|error| Missed::Failed(error.to_string()))?;
    Ok(HashSeq::try_from(links)
        .map_err(|_| Missed::Failed("it is not a bundle".to_string()))?
        .iter()
        .collect())
}

#[cfg(test)]
mod tests {
    use iroh_blobs::BlobsProtocol;

    use super::*;

    async fn store() -> (tempfile::TempDir, Blobs) {
        let folder = tempfile::tempdir().unwrap();
        let blobs = Blobs::open(folder.path()).await.unwrap();
        (folder, blobs)
    }

    /// Whoever serves a blob, a device asks its size before it fetches it.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_blob_over_the_cap_is_refused_before_it_is_fetched() {
        let (_theirs, provider_blobs) = store().await;
        let too_large = vec![1u8; MAX_BLOB_BYTES as usize + 1];
        let kept = provider_blobs.put(too_large).await.unwrap();
        let fits = provider_blobs.put(b"a picture".to_vec()).await.unwrap();
        let provider = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
            .bind()
            .await
            .unwrap();
        let _router = iroh::protocol::Router::builder(provider.clone())
            .accept(
                iroh_blobs::ALPN,
                BlobsProtocol::new(provider_blobs.store(), None),
            )
            .spawn();
        let (_ours, blobs) = store().await;
        let me = iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
            .bind()
            .await
            .unwrap();
        let connect = async || me.connect(provider.addr(), iroh_blobs::ALPN).await.unwrap();

        let refused = fetch_capped(&blobs, connect().await, kept.hash()).await;
        assert!(matches!(refused, Err(Missed::TooLarge(_))));
        assert_eq!(blobs.size(kept.hash()).await, None);

        assert!(
            fetch_capped(&blobs, connect().await, fits.hash())
                .await
                .is_ok()
        );
        assert!(blobs.has(fits.hash()).await);
    }
}

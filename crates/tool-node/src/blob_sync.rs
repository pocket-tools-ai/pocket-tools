//! A tool's blobs on the move, as Dash Chat moves media: its node serves the
//! blobs the tool's operations name to whoever is in its network, and
//! fetches those named by what it receives, from the operation's author,
//! from others in the network and from the mailbox. Handing them to the
//! mailbox is the mailboxes' own blob sync, which reads what each operation
//! names from `ToolMailboxStore`.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use iroh::{EndpointAddr, address_lookup::memory::MemoryLookup, endpoint::Connection};
use iroh_blobs::{
    BlobsProtocol, Hash,
    api::TempTag,
    hashseq::HashSeq,
    provider::events::{
        AbortReason, ConnectMode, EventMask, EventSender, ObserveMode, ProviderMessage, RequestMode,
    },
};
use tokio::sync::{Notify, broadcast};
use tool::{BlobHash, BundleHash, ToolBundle, TopicId, VERSIONS_TOPIC_TYPE};

use crate::{
    Blobs, ToolNode, ToolNodeError, ToolStore,
    blobs::{MAX_BLOB_BYTES, blob_hash, collection_root, iroh_hash, op_tag},
    versions::{CHANGE_REQUEST_OP_TYPE, VERSION_OP_TYPE},
};

/// The network Dash Chat's mailboxes serve blobs in: they are started
/// without a network id of their own.
pub(crate) const MAILBOX_NETWORK_ID: [u8; 32] = *dashchat_utils::NETWORK_ID;

/// How long a blob a tool stored waits for an operation to name it.
const UNNAMED_FOR: Duration = Duration::from_secs(60 * 60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const FETCH_TIMEOUT: Duration = Duration::from_secs(60);
const FIRST_RETRY: Duration = Duration::from_secs(2);
const LAST_RETRY: Duration = Duration::from_secs(30);
/// A blob still missing is tried again at least this often.
const PASS_INTERVAL: Duration = Duration::from_secs(5);

/// The blobs protocol on another network: the mailbox's.
pub(crate) fn mailbox_alpn() -> Vec<u8> {
    p2panda_core::Hash::digest([iroh_blobs::ALPN, &MAILBOX_NETWORK_ID].concat())
        .as_bytes()
        .to_vec()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// The bytes themselves.
    Raw,
    /// A bundle: the collection and every file in it.
    Bundle,
}

/// Someone who may have a blob.
enum Provider {
    Mailbox(EndpointAddr),
    Peer(p2panda::NodeId),
}

struct Wanted {
    shape: Shape,
    topic: TopicId,
    author: String,
    next_try: Instant,
    wait: Duration,
}

/// Why a blob could not be fetched from someone.
enum Missed {
    /// Larger than any blob may be: nobody is asked for it again.
    TooLarge(u64),
    Failed(String),
}

#[derive(Default)]
struct State {
    wanted: HashMap<Hash, Wanted>,
    /// Blobs a tool stored that no operation names yet.
    unnamed: HashMap<Hash, (TempTag, Instant)>,
    /// What a bundle holds besides itself: served with it.
    in_bundles: HashSet<Hash>,
    mailbox: Option<EndpointAddr>,
}

/// The node's side of its blobs. Cheap to clone.
#[derive(Clone)]
pub(crate) struct BlobSync {
    pub blobs: Blobs,
    store: ToolStore,
    endpoint: p2panda::Endpoint,
    iroh: iroh::Endpoint,
    /// Where the mailbox is, for its endpoint to dial it by its id.
    mailbox_addresses: MemoryLookup,
    me: String,
    state: Arc<Mutex<State>>,
    want_more: Arc<Notify>,
    arrived: broadcast::Sender<BlobHash>,
}

impl BlobSync {
    /// Serves blobs on the tool's endpoint: whoever is not in its network
    /// does not even speak its protocol there, as it is named after the
    /// network. Only blobs its operations name are served, and nothing is
    /// taken from anyone who pushes.
    pub async fn start(
        blobs: Blobs,
        store: ToolStore,
        endpoint: p2panda::Endpoint,
        me: String,
    ) -> Result<(Self, tokio::task::JoinHandle<()>), String> {
        let iroh = endpoint.endpoint().await.map_err(|e| e.to_string())?;
        let mailbox_addresses = MemoryLookup::new();
        iroh.address_lookup()
            .map_err(|e| e.to_string())?
            .add(mailbox_addresses.clone());
        let mask = EventMask {
            connected: ConnectMode::None,
            get: RequestMode::Intercept,
            get_many: RequestMode::Intercept,
            push: RequestMode::Intercept,
            observe: ObserveMode::Intercept,
            ..EventMask::DEFAULT
        };
        let (events, requests) = EventSender::channel(64, mask);
        let protocol = BlobsProtocol::new(blobs.store(), Some(events));
        endpoint
            .accept(iroh_blobs::ALPN, protocol)
            .await
            .map_err(|e| e.to_string())?;
        let (arrived, _) = broadcast::channel(256);
        let sync = BlobSync {
            blobs,
            store,
            endpoint,
            iroh,
            mailbox_addresses,
            me,
            state: Arc::default(),
            want_more: Arc::default(),
            arrived,
        };
        sync.want_what_is_named();
        let serving = tokio::spawn(sync.clone().serve(requests));
        Ok((sync, serving))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Each blob that arrives on this device, from whoever had it.
    pub fn arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.arrived.subscribe()
    }

    async fn servable(&self, hash: Hash) -> bool {
        if self.state().in_bundles.contains(&hash) {
            return true;
        }
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || store.names_blob(&blob_hash(hash)).unwrap_or(false))
            .await
            .unwrap_or(false)
    }

    async fn verdict(&self, hash: Hash) -> Result<(), AbortReason> {
        if self.servable(hash).await {
            Ok(())
        } else {
            Err(AbortReason::Permission)
        }
    }

    async fn serve(self, mut requests: tokio::sync::mpsc::Receiver<ProviderMessage>) {
        while let Some(request) = requests.recv().await {
            match request {
                ProviderMessage::GetRequestReceived(asked) => {
                    let verdict = self.verdict(asked.inner.request.hash).await;
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::GetManyRequestReceived(asked) => {
                    let mut verdict = Ok(());
                    for hash in asked.inner.request.hashes.iter() {
                        if self.verdict(*hash).await.is_err() {
                            verdict = Err(AbortReason::Permission);
                        }
                    }
                    asked.tx.send(verdict).await.ok();
                }
                ProviderMessage::ObserveRequestReceived(asked) => {
                    let verdict = self.verdict(asked.inner.request.hash).await;
                    asked.tx.send(verdict).await.ok();
                }
                // Nobody writes into this device's store.
                ProviderMessage::PushRequestReceived(asked) => {
                    asked.tx.send(Err(AbortReason::Permission)).await.ok();
                }
                _ => {}
            }
        }
    }

    /// Keeps bytes a tool stored, for a while: an operation that names them
    /// keeps them from then on.
    pub async fn keep_unnamed(&self, bytes: Vec<u8>) -> std::io::Result<BlobHash> {
        if bytes.len() as u64 > MAX_BLOB_BYTES {
            return Err(std::io::Error::other(format!(
                "a blob may weigh {MAX_BLOB_BYTES} bytes"
            )));
        }
        let kept = self.blobs.put(bytes).await?;
        let hash = kept.hash();
        let now = Instant::now();
        let mut state = self.state();
        state
            .unnamed
            .retain(|_, (_, since)| now.duration_since(*since) < UNNAMED_FOR);
        state.unnamed.insert(hash, (kept, now));
        Ok(blob_hash(hash))
    }

    /// Keeps the blobs an operation names, for as long as it is kept.
    pub async fn keep_named(&self, op: &str, topic_type: &str, blobs: &[BlobHash]) {
        let network = self.store.tool().network_id();
        for blob in blobs {
            let content = if topic_type == VERSIONS_TOPIC_TYPE {
                collection_root(BundleHash::from(*blob.as_bytes()))
            } else {
                iroh_hash(*blob).into()
            };
            if let Err(error) = self.blobs.tag(op_tag(network, op, *blob), content).await {
                eprintln!("Could not keep blob {blob}: {error}");
            }
            if topic_type == VERSIONS_TOPIC_TYPE {
                self.serve_bundle(BundleHash::from(*blob.as_bytes())).await;
            }
            self.state().unnamed.remove(&iroh_hash(*blob));
        }
    }

    /// Lets go of the blobs an operation named.
    pub async fn let_go(&self, op: &str, blobs: &[BlobHash]) {
        let network = self.store.tool().network_id();
        for blob in blobs {
            let _ = self.blobs.untag(op_tag(network, op, *blob)).await;
        }
    }

    async fn serve_bundle(&self, bundle: BundleHash) {
        let held = self.blobs.bundle_blobs(bundle).await;
        self.state().in_bundles.extend(held);
    }

    /// The mailbox blobs can come from, once it has been reached.
    pub fn reach_mailbox(&self, mailbox: EndpointAddr) {
        self.mailbox_addresses.add_endpoint_info(mailbox.clone());
        self.state().mailbox = Some(mailbox);
        self.want_more.notify_one();
    }

    /// Wants every blob the operations on this device name, that it may
    /// need: all of them in the tool's own topics; in its versions, the
    /// newest version's bundle, and the bundles of change requests if this
    /// device is the tool's author or asked for them.
    pub fn want_what_is_named(&self) {
        let Ok(ops) = self.store.ops_naming_blobs() else {
            return;
        };
        let author = self.store.tool().genesis().map(|g| g.author.clone());
        let newest = self.store.versions().ok().and_then(|v| v.last().cloned());
        for (topic, topic_type, op) in ops {
            let shape = if topic_type == VERSIONS_TOPIC_TYPE {
                let wanted = match op.op_type.as_str() {
                    VERSION_OP_TYPE => newest.as_ref().is_some_and(|v| v.hash == op.hash),
                    CHANGE_REQUEST_OP_TYPE => {
                        op.author == self.me || author.as_deref() == Some(self.me.as_str())
                    }
                    _ => false,
                };
                if !wanted {
                    // Earlier bundles go once nothing else keeps them: the
                    // app keeps the one the tool runs.
                    let this = self.clone();
                    tokio::spawn(async move { this.let_go(&op.hash, &op.blobs).await });
                    continue;
                }
                Shape::Bundle
            } else {
                Shape::Raw
            };
            self.want(&op.hash, &topic_type, topic, &op.author, &op.blobs, shape);
        }
    }

    fn want(
        &self,
        op: &str,
        topic_type: &str,
        topic: TopicId,
        author: &str,
        blobs: &[BlobHash],
        shape: Shape,
    ) {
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
        let (op, topic_type, blobs) = (op.to_string(), topic_type.to_string(), blobs.to_vec());
        tokio::spawn(async move { this.keep_named(&op, &topic_type, &blobs).await });
        if added {
            self.want_more.notify_one();
        }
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
                            eprintln!("Refused blob {hash}: it weighs {size} bytes");
                        }
                        state.wanted.remove(&hash);
                    }
                    Err(Missed::Failed(reason)) => {
                        if let Some(wanted) = state.wanted.get_mut(&hash) {
                            if wanted.wait < LAST_RETRY && wanted.wait * 2 >= LAST_RETRY {
                                eprintln!("Blob {hash} is still missing: {reason}");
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

    /// Those who may have a blob of the topic, as Dash Chat asks them: the
    /// mailbox first, then the author of the operation that names it, then
    /// everyone else who wrote there.
    fn providers(&self, topic: TopicId, author: &str) -> Vec<Provider> {
        let mut peers = vec![author.to_string()];
        if let Ok(logs) = self.store.logs(&topic) {
            peers.extend(logs.into_iter().map(|log| log.author));
        }
        let mut seen = HashSet::new();
        let peers = peers
            .into_iter()
            .filter(|peer| *peer != self.me && seen.insert(peer.clone()))
            .filter_map(|peer| peer.parse().ok())
            .map(Provider::Peer);
        let mailbox = self.state().mailbox.clone();
        mailbox
            .map(Provider::Mailbox)
            .into_iter()
            .chain(peers)
            .collect()
    }

    async fn connect(&self, provider: Provider) -> Option<Connection> {
        let dialing = async {
            match provider {
                Provider::Peer(peer) => self
                    .endpoint
                    .connect(peer, iroh_blobs::ALPN)
                    .await
                    .map_err(|error| error.to_string()),
                Provider::Mailbox(mailbox) => self
                    .iroh
                    .connect(mailbox, &mailbox_alpn())
                    .await
                    .map_err(|error| error.to_string()),
            }
        };
        tokio::time::timeout(CONNECT_TIMEOUT, dialing)
            .await
            .ok()?
            .ok()
    }

    /// Fetches the blobs this device lacks, in order, from whoever has them,
    /// over one connection for as long as it serves them.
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
            let Some(connection) = self.connect(provider).await else {
                continue;
            };
            while let Some(hash) = missing.first().copied() {
                match fetch_capped(&self.blobs, connection.clone(), hash).await {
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

    /// Pushes blobs to the mailbox over iroh, as Dash Chat does before
    /// falling back to uploading them.
    pub fn pusher(&self) -> mailbox_client::IrohPusher {
        mailbox_client::IrohPusher::new(
            self.iroh.clone(),
            self.blobs.store().clone(),
            mailbox_alpn(),
        )
    }

    /// Wants the blobs an operation just received names.
    pub fn received(&self, topic: TopicId, op: &tool::Op) {
        if op.blobs.is_empty() {
            return;
        }
        // Versions and change requests wait until they are judged: whether
        // their bundle is wanted depends on what else is there.
        let Ok(Some(topic_type)) = self.store.topic_type(&topic) else {
            return;
        };
        if topic_type == VERSIONS_TOPIC_TYPE {
            self.want_what_is_named();
            return;
        }
        self.want(
            &op.hash,
            &topic_type,
            topic,
            &op.author,
            &op.blobs,
            Shape::Raw,
        );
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

/// A blob as a tool shows it.
pub struct ShownBlob {
    pub bytes: Vec<u8>,
    /// What the tool said it was when it stored it, if it was on this
    /// device.
    pub mime: Option<String>,
}

impl ToolNode {
    /// Keeps bytes the tool stored, `mime` saying what they are; gives
    /// their hash. They are kept for a while, and for good once an
    /// operation names them.
    pub async fn store_blob(&self, bytes: Vec<u8>, mime: &str) -> Result<BlobHash, ToolNodeError> {
        // Room for it to be encrypted, if it goes to a private topic.
        let room = MAX_BLOB_BYTES as usize - crate::blob_crypto::ENCRYPTION_OVERHEAD;
        if bytes.len() > room {
            return Err(ToolNodeError::Blobs(format!(
                "a blob may weigh {room} bytes"
            )));
        }
        let hash = self
            .blob_sync
            .keep_unnamed(bytes)
            .await
            .map_err(|error| ToolNodeError::Blobs(error.to_string()))?;
        self.store().set_blob_type(&hash, mime)?;
        Ok(hash)
    }

    /// A blob the tool shows: one it stored, or one an operation names,
    /// once it is on this device.
    pub async fn blob(&self, hash: &BlobHash) -> Result<Option<ShownBlob>, ToolNodeError> {
        let Some(bytes) = self.blob_sync.blobs.read(hash).await else {
            return Ok(None);
        };
        let bytes = self.readable(hash, bytes).await?;
        let mime = self.store().blob_type(hash)?;
        Ok(Some(ShownBlob { bytes, mime }))
    }

    /// Each blob that arrives on this device from someone else.
    pub fn blobs_arrived(&self) -> broadcast::Receiver<BlobHash> {
        self.blob_sync.arrived()
    }

    /// Where others in the tool's network dial this node.
    pub fn endpoint_addr(&self) -> EndpointAddr {
        self.blob_sync.iroh.addr()
    }

    /// The device's blob store.
    pub fn blobs(&self) -> &Blobs {
        &self.blob_sync.blobs
    }
}

/// The bundle a link names, fetched from the mailbox at `mailbox` over
/// `endpoint`: its list, then each file this device lacks, each asked its
/// size first.
pub async fn fetch_bundle_from_mailbox(
    blobs: &Blobs,
    endpoint: &iroh::Endpoint,
    mailbox: EndpointAddr,
    bundle: BundleHash,
) -> Result<ToolBundle, String> {
    let alpn = mailbox_alpn();
    let connection = tokio::time::timeout(CONNECT_TIMEOUT, endpoint.connect(mailbox, &alpn))
        .await
        .map_err(|_| "the mailbox took too long to answer".to_string())?
        .map_err(|error| error.to_string())?;
    let root = iroh_hash(bundle);
    let missed = |missed: Missed| match missed {
        Missed::TooLarge(size) => format!("a blob of it weighs {size} bytes"),
        Missed::Failed(reason) => reason,
    };
    if !blobs.has(root).await {
        fetch_capped(blobs, connection.clone(), root)
            .await
            .map_err(missed)?;
    }
    for link in links(blobs, root).await.map_err(missed)? {
        if !blobs.has(link).await {
            fetch_capped(blobs, connection.clone(), link)
                .await
                .map_err(missed)?;
        }
    }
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

impl ToolNode {
    /// Refused unless the whole bundle is on this device.
    pub(crate) async fn has_bundle(&self, bundle: BundleHash) -> Result<(), ToolNodeError> {
        match self.blobs().read_bundle(bundle).await {
            Ok(Some(_)) => Ok(()),
            Ok(None) => Err(ToolNodeError::Blobs(format!(
                "the bundle {bundle} is not on this device"
            ))),
            Err(error) => Err(ToolNodeError::Blobs(error.to_string())),
        }
    }

    /// Hands every blob of the bundle to the mailboxes this node reaches,
    /// and waits until they hold it, up to `patience`. False if they don't
    /// by then.
    pub async fn hand_bundle_to_mailboxes(&self, bundle: BundleHash, patience: Duration) -> bool {
        let blobs = self.blobs().bundle_blobs(bundle).await;
        let handed = async {
            let mut announced = HashSet::new();
            loop {
                let mailboxes = self.mailboxes.active_mailbox_ids().borrow().clone();
                let mut all_held = !mailboxes.is_empty();
                for mailbox in mailboxes {
                    let Some(tracked) = self.mailboxes.tracked_mailbox(&mailbox).await else {
                        all_held = false;
                        continue;
                    };
                    let client = tracked.client().await;
                    if announced.insert(mailbox.clone()) {
                        let delivery = mailbox_client::blobs::blob_delivery::BlobDelivery::new(
                            client.clone(),
                            Some(Arc::new(crate::mailbox::BlobsReader(self.blobs().clone()))),
                            self.mailboxes.blob_tracker().clone(),
                            self.mailboxes.upload_tracker(),
                        );
                        if delivery.publish(blobs.clone()).await.is_err() {
                            announced.remove(&mailbox);
                        }
                    }
                    for blob in &blobs {
                        if !client.has_blob(*blob).await.unwrap_or(false) {
                            all_held = false;
                        }
                    }
                }
                if all_held {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        };
        tokio::time::timeout(patience, handed).await.is_ok()
    }
}

#[cfg(test)]
mod tests {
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

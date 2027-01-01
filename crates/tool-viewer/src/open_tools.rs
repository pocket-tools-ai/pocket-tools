use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use tokio::sync::watch;
use tool::{
    Author, BlobHash, BundleHash, InviteCode, NetworkId, PreferredLanguages, Tool, ToolError,
    ToolId,
};
use tool_frame::{FolderFile, FolderRequest};
use tool_node::{Blobs, Credentials, NewestVersionCheck, ToolNode, ToolNodeConfig, ToolNodeError};
use tool_relay::{InviteLinks, InvitedTool};

use crate::{Config, Limits};

/// Touched each time the tool's node opens or closes.
const LAST_VIEWED: &str = "last-viewed";
/// Once the relay has sent its author's versions, how long the one a link names
/// has to be among them.
const REST_OF_VERSIONS_TIMEOUT: Duration = Duration::from_secs(2);
/// A relay that does not answer would otherwise have a made-up link keep a tool
/// from everybody, though its versions are here.
const RELAYS_LIST_TIMEOUT: Duration = Duration::from_secs(10);
const MOST_VERSIONS_TRIED: usize = 5;
const LOOK_FOR_IDLE_EVERY: Duration = Duration::from_secs(30);
const LOOK_FOR_NEWER_EVERY: Duration = Duration::from_secs(10);
const LOOK_FOR_FORGOTTEN_EVERY: Duration = Duration::from_secs(60 * 60);

#[derive(thiserror::Error, Debug)]
pub enum ViewError {
    #[error("this link leads to no tool, or not any more")]
    LinkLeadsNowhere,
    #[error("whether this link still works could not be checked: {0}")]
    LinkNotChecked(anyhow::Error),
    #[error("the tool could not be fetched: {0}")]
    Fetch(String),
    #[error("these files are not a tool that works: {0}")]
    NotATool(#[from] ToolError),
    #[error("its author has not published this version of the tool")]
    NotPublished,
    #[error("too many tools are being shown right now: try again in a while")]
    Busy,
    #[error(transparent)]
    Node(#[from] ToolNodeError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

struct ViewerCount {
    watching: usize,
    nobody_since: Option<Instant>,
}

struct OpenTool {
    node: Arc<ToolNode>,
    bundle: BundleHash,
    /// The newest version, if it is one that can't be run.
    refused: Option<BundleHash>,
    viewer_count: Arc<Mutex<ViewerCount>>,
    /// Dropped with the rest, which tells the pages that look at it.
    running: watch::Sender<()>,
}

impl OpenTool {
    fn guard_for_viewer(&self) -> ViewerGuard {
        let mut viewer_count = locked(&self.viewer_count);
        viewer_count.watching += 1;
        viewer_count.nobody_since = None;
        ViewerGuard {
            node: self.node.clone(),
            viewer_count: self.viewer_count.clone(),
            running: self.running.subscribe(),
        }
    }

    fn newest_version_to_try(&self) -> Option<BundleHash> {
        let versions = self.node.versions().list_versions().ok()?;
        let newest = versions.last()?.bundle;
        (newest != self.bundle && Some(newest) != self.refused).then_some(newest)
    }
}

// Each network is locked on its own: opening one, which may wait for its
// author's versions, holds up no other.
type Slot = Arc<tokio::sync::Mutex<Option<OpenTool>>>;

#[derive(Clone, Copy)]
struct KnownBundle {
    network_id: NetworkId,
    author: Author,
}

impl KnownBundle {
    fn of(tool: &Tool) -> Self {
        KnownBundle {
            network_id: tool.network_id(),
            author: tool.genesis().author,
        }
    }
}

#[derive(Clone)]
pub struct OpenTools(Arc<Inner>);

struct Inner {
    blobs: Blobs,
    credentials: Credentials,
    relays: tool_node::Relays,
    invite_links: Arc<dyn InviteLinks>,
    iroh_relay: Option<tool_node::RelayUrl>,
    networks_dir: PathBuf,
    limits: Limits,
    slots: Mutex<HashMap<ToolId, Slot>>,
    /// Whose each bundle a link led to is, once fetched.
    known_bundles: Mutex<HashMap<BundleHash, KnownBundle>>,
    open_count: AtomicUsize,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().expect("never poisoned")
}

/// It signs nothing anyone reads, so a new one is as good.
pub fn credentials_in(data_dir: &Path) -> io::Result<Credentials> {
    std::fs::create_dir_all(data_dir)?;
    tool_node::load_or_create_credentials(data_dir)
}

fn touch(dir: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::File::create(dir.join(LAST_VIEWED))?;
    Ok(())
}

fn last_viewed(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir.join(LAST_VIEWED))
        .and_then(|marker| marker.modified())
        .ok()
}

/// The tool's node stays open while this is held, unless its author publishes
/// a newer version.
pub struct ViewerGuard {
    pub node: Arc<ToolNode>,
    viewer_count: Arc<Mutex<ViewerCount>>,
    running: watch::Receiver<()>,
}

impl ViewerGuard {
    pub async fn wait_until_node_is_replaced(&self) {
        let mut running = self.running.clone();
        // Nothing is ever sent: it ends once the sender is dropped.
        while running.changed().await.is_ok() {}
    }
}

impl Drop for ViewerGuard {
    fn drop(&mut self) {
        let mut viewer_count = locked(&self.viewer_count);
        viewer_count.watching -= 1;
        if viewer_count.watching == 0 {
            viewer_count.nobody_since = Some(Instant::now());
        }
    }
}

impl OpenTools {
    pub async fn open(config: &Config) -> io::Result<Self> {
        std::fs::create_dir_all(&config.data_dir)?;
        let blobs = Blobs::open(&config.data_dir.join("blobs")).await?;
        Ok(OpenTools(Arc::new(Inner {
            blobs,
            credentials: credentials_in(&config.data_dir)?,
            relays: config.relays.clone(),
            invite_links: config.invite_links.clone(),
            iroh_relay: config.iroh_relay.clone(),
            networks_dir: config.data_dir.join("networks"),
            limits: config.limits.clone(),
            slots: Mutex::default(),
            known_bundles: Mutex::default(),
            open_count: AtomicUsize::new(0),
        })))
    }

    fn slot(&self, tool_id: ToolId) -> Slot {
        locked(&self.0.slots).entry(tool_id).or_default().clone()
    }

    fn all_slots(&self) -> Vec<(ToolId, Slot)> {
        locked(&self.0.slots)
            .iter()
            .map(|(tool_id, slot)| (*tool_id, slot.clone()))
            .collect()
    }

    fn network_dir(&self, network_id: NetworkId) -> PathBuf {
        self.0.networks_dir.join(network_id.to_string())
    }

    /// Asks each time, also for a tool that is open or was fetched before: its author may have
    /// reset the link since.
    pub async fn open_tool_for_viewer(&self, code: &InviteCode) -> Result<ViewerGuard, ViewError> {
        let InvitedTool { author, bundle } = self.check_link(code).await?;
        let known = locked(&self.0.known_bundles).get(&bundle).copied();
        let (known, tool) = match known {
            Some(known) => (known, None),
            None => {
                let tool = self.fetch(bundle).await?;
                let known = KnownBundle::of(&tool);
                locked(&self.0.known_bundles).insert(bundle, known);
                (known, Some(tool))
            }
        };
        // Someone else's link to the tool, which its author could not reset.
        if known.author != author {
            return Err(ViewError::LinkLeadsNowhere);
        }
        let tool_id = known.network_id.tool_id();
        let slot = self.slot(tool_id);
        self.wait_for_newest_version(&slot, bundle).await;
        let mut open = slot.lock().await;
        self.move_to_newest_version(&mut open).await?;
        if open.is_none() {
            let tool = match tool {
                Some(tool) => tool,
                None => self.fetch(bundle).await?,
            };
            *open = Some(self.start(tool, bundle).await?);
        }
        Ok(open.as_ref().expect("opened").guard_for_viewer())
    }

    pub async fn check_link(&self, code: &InviteCode) -> Result<InvitedTool, ViewError> {
        let opened = self.0.invite_links.open_invite_link(code).await;
        opened
            .map_err(ViewError::LinkNotChecked)?
            .ok_or(ViewError::LinkLeadsNowhere)
    }

    /// A link just shared may get here before the version it names. The slot is
    /// not held meanwhile: a made-up link keeps the tool from nobody else.
    async fn wait_for_newest_version(&self, slot: &Slot, linked: BundleHash) {
        let (watching, running, refused) = match slot.lock().await.as_ref() {
            Some(open) => (open.guard_for_viewer(), open.bundle, open.refused),
            None => return,
        };
        let node = &watching.node;
        let newest_arrived = async {
            if linked != running {
                self.is_published(node, linked).await;
            }
            let versions = node.versions().list_versions().unwrap_or_default();
            let Some(newest) = versions.last() else {
                return;
            };
            if newest.bundle == running || Some(newest.bundle) == refused {
                return;
            }
            // The node fetches it too, but whoever asks now would see the old one.
            if let Err(error) = self.fetch(newest.bundle).await {
                tracing::warn!(bundle = %newest.bundle, %error, "the newest version did not come");
            }
        };
        tokio::select! {
            () = newest_arrived => {}
            () = watching.wait_until_node_is_replaced() => {}
            () = tokio::time::sleep(self.0.limits.versions_timeout) => {}
        }
    }

    /// Leaves the slot empty only if the newest version fails to open.
    async fn move_to_newest_version(&self, slot: &mut Option<OpenTool>) -> Result<(), ViewError> {
        let Some(open) = slot else {
            return Ok(());
        };
        let Some(newest) = open.newest_version_to_try() else {
            return Ok(());
        };
        let tool_id = open.node.tool().id();
        let checked = open.node.versions().check_newest_version(open.bundle).await;
        let (tool, bundle) = match checked {
            Ok(NewestVersionCheck::Ready { tool, bundle }) => (tool, bundle),
            Ok(NewestVersionCheck::Refused(reason)) => {
                tracing::warn!(%tool_id, %reason, "the newest version is refused");
                open.refused = Some(newest);
                return Ok(());
            }
            Ok(NewestVersionCheck::UpToDate | NewestVersionCheck::BundleNotArrivedYet) => {
                return Ok(());
            }
            Err(error) => {
                tracing::warn!(%tool_id, %error, "the newest version could not be checked");
                return Ok(());
            }
        };
        // Two nodes can't run on the same network's folder.
        if let Some(replaced) = slot.take() {
            replaced.node.close().await;
        }
        match self.open_node(tool, bundle).await {
            Ok(node) => {
                *slot = Some(self.opened(node, bundle));
                Ok(())
            }
            Err(error) => {
                self.0.open_count.fetch_sub(1, Ordering::SeqCst);
                Err(error)
            }
        }
    }

    /// So that a page left open shows it too.
    pub async fn move_open_tools_to_newest_version(&self) {
        for (tool_id, slot) in self.all_slots() {
            // One that is opening does so on its newest version.
            let Ok(mut open) = slot.try_lock() else {
                continue;
            };
            if let Err(error) = self.move_to_newest_version(&mut open).await {
                tracing::warn!(%tool_id, %error, "its newest version could not be opened");
            }
        }
    }

    async fn fetch(&self, bundle: BundleHash) -> Result<Tool, ViewError> {
        let files = match self.0.blobs.read_bundle(bundle).await? {
            Some(files) => files,
            None => {
                let relay = self.0.relays.blobs.as_ref();
                tool_node::fetch_bundle_from_relay(&self.0.blobs, relay, bundle)
                    .await
                    .map_err(ViewError::Fetch)?
            }
        };
        let compiled = tokio::task::spawn_blocking(move || files.compile());
        Ok(compiled.await.map_err(io::Error::other)??)
    }

    async fn start(&self, tool: Tool, bundle: BundleHash) -> Result<OpenTool, ViewError> {
        let limit = self.0.limits.max_open_tools;
        let counted = self
            .0
            .open_count
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |open| {
                (open < limit).then_some(open + 1)
            });
        if counted.is_err() {
            return Err(ViewError::Busy);
        }
        let started = self.start_counted(tool, bundle).await;
        if started.is_err() {
            self.0.open_count.fetch_sub(1, Ordering::SeqCst);
        }
        started
    }

    async fn start_counted(&self, tool: Tool, bundle: BundleHash) -> Result<OpenTool, ViewError> {
        let network_id = tool.network_id();
        let synced_before = self.network_dir(network_id).exists();
        let node = self.open_node(Arc::new(tool), bundle).await?;
        if !self.is_published(&node, bundle).await {
            let finding = self.newest_working_version(&node);
            let newest = tokio::time::timeout(self.0.limits.versions_timeout, finding)
                .await
                .unwrap_or_else(|_| Err(ViewError::Fetch("it took too long".to_string())));
            node.close().await;
            // Anyone can hand the relay a bundle: one nobody published is
            // kept no longer than it took to find out. What was synced of the
            // network before stays: the relay may only have been slow.
            if !synced_before {
                self.delete_tool_data(network_id).await;
            }
            // Whoever asks for the tool next waits for this one, so it opens
            // on what its author did publish: waiting out each made-up
            // version would keep the tool from everybody.
            let (tool, newest) = newest?.ok_or(ViewError::NotPublished)?;
            let node = self.open_node(tool, newest).await?;
            return Ok(self.opened(node, newest));
        }
        let checked = match node.versions().check_newest_version(bundle).await {
            Ok(checked) => checked,
            Err(error) => {
                node.close().await;
                return Err(error.into());
            }
        };
        let (node, bundle) = match checked {
            NewestVersionCheck::Ready { tool, bundle } => {
                node.close().await;
                (self.open_node(tool, bundle).await?, bundle)
            }
            NewestVersionCheck::Refused(reason) => {
                tracing::warn!(tool_id = %node.tool().id(), %reason, "the newest version is refused");
                (node, bundle)
            }
            NewestVersionCheck::UpToDate | NewestVersionCheck::BundleNotArrivedYet => {
                (node, bundle)
            }
        };
        Ok(self.opened(node, bundle))
    }

    async fn is_published(&self, node: &ToolNode, bundle: BundleHash) -> bool {
        let timeout = self.0.limits.versions_timeout;
        // The versions synced on an earlier visit are here from the start, and
        // say nothing of the ones published since.
        let rest_of_versions_came = async {
            let relays_list = node.wait_until_versions_synced_with_relay();
            let _ = tokio::time::timeout(RELAYS_LIST_TIMEOUT, relays_list).await;
            if node.wait_until_author_published_any_version(timeout).await {
                tokio::time::sleep(REST_OF_VERSIONS_TIMEOUT).await;
            }
        };
        tokio::select! {
            // It may have come just as the wait for it ended.
            biased;
            published = node.wait_until_author_published_bundle(bundle, timeout) => published,
            () = rest_of_versions_came => false,
        }
    }

    async fn newest_working_version(
        &self,
        node: &ToolNode,
    ) -> Result<Option<(Arc<Tool>, BundleHash)>, ViewError> {
        let versions = node.versions().list_versions();
        let versions = versions.map_err(ToolNodeError::from)?;
        let mut earlier_versions = versions.as_slice();
        for _ in 0..MOST_VERSIONS_TRIED {
            let Some((version, before)) = earlier_versions.split_last() else {
                break;
            };
            earlier_versions = before;
            match self.fetch(version.bundle).await {
                Ok(_) => {}
                // The relay may only be failing: the tool would stay open on an
                // older version for everybody.
                Err(error @ ViewError::Fetch(_)) if !self.is_missing(version.bundle).await => {
                    return Err(error);
                }
                Err(error @ (ViewError::Fetch(_) | ViewError::NotATool(_))) => {
                    tracing::warn!(bundle = %version.bundle, %error, "a version is passed over");
                    continue;
                }
                Err(error) => return Err(error),
            }
            let checked = node.versions().check_version(version, before).await?;
            if let NewestVersionCheck::Ready { tool, bundle } = checked {
                return Ok(Some((tool, bundle)));
            }
            tracing::warn!(bundle = %version.bundle, ?checked, "a version is refused");
        }
        Ok(None)
    }

    async fn is_missing(&self, bundle: BundleHash) -> bool {
        let blob = BlobHash::from(bundle);
        matches!(self.0.relays.blobs.has(&blob).await, Ok(false))
    }

    fn opened(&self, node: ToolNode, bundle: BundleHash) -> OpenTool {
        let known = KnownBundle::of(node.tool());
        locked(&self.0.known_bundles).insert(bundle, known);
        tracing::info!(tool_id = %node.tool().id(), "opened");
        OpenTool {
            node: Arc::new(node),
            bundle,
            refused: None,
            // Nobody may come: its pages may all be gone by now.
            viewer_count: Arc::new(Mutex::new(ViewerCount {
                watching: 0,
                nobody_since: Some(Instant::now()),
            })),
            running: watch::Sender::new(()),
        }
    }

    async fn open_node(&self, tool: Arc<Tool>, bundle: BundleHash) -> Result<ToolNode, ViewError> {
        let network_id = tool.network_id();
        let dir = self.network_dir(network_id);
        touch(&dir)?;
        // As on a device that has the tool installed.
        let blobs = &self.0.blobs;
        let (_, _kept) = blobs.put_bundle(tool.bundle()).await?;
        blobs.keep_running_bundles(network_id, &[bundle]).await?;
        Ok(ToolNode::open(ToolNodeConfig {
            tool,
            credentials: self.0.credentials.clone(),
            blobs: blobs.clone(),
            relays: Some(self.0.relays.clone()),
            iroh_relay: self.0.iroh_relay.clone(),
            dir,
        })
        .await?)
    }

    pub async fn read_folder_file(
        &self,
        tool_id: ToolId,
        request: &FolderRequest<'_>,
        preferred: &PreferredLanguages,
    ) -> Option<FolderFile> {
        let slot = locked(&self.0.slots).get(&tool_id).cloned()?;
        let node = slot.lock().await.as_ref()?.node.clone();
        match request {
            FolderRequest::ToolApi
            | FolderRequest::ErrorReporter
            | FolderRequest::Fetch
            | FolderRequest::OutsideLinks
            | FolderRequest::ExternalPagesScript
            // Only the app opens them.
            | FolderRequest::ExternalPage(_) => None,
            FolderRequest::Texts => Some(tool_frame::texts_file(&node.tool().texts_for(preferred))),
            FolderRequest::File(path) => node.tool().ui_file(path).map(|bytes| FolderFile {
                bytes: bytes.to_vec(),
                mime: None,
            }),
            FolderRequest::Blob(hash) => {
                let shown = node.read_blob(hash).await.ok()??;
                Some(FolderFile {
                    bytes: shown.bytes,
                    mime: shown.mime,
                })
            }
        }
    }

    pub fn start_looking_after_open_tools(&self) {
        let open_tools = self.clone();
        tokio::spawn(async move {
            let mut idle = tokio::time::interval(LOOK_FOR_IDLE_EVERY);
            let mut newer = tokio::time::interval(LOOK_FOR_NEWER_EVERY);
            let mut forgotten = tokio::time::interval(LOOK_FOR_FORGOTTEN_EVERY);
            loop {
                tokio::select! {
                    _ = idle.tick() => open_tools.close_idle().await,
                    _ = newer.tick() => open_tools.move_open_tools_to_newest_version().await,
                    _ = forgotten.tick() => open_tools.delete_tools_not_viewed_lately().await,
                }
            }
        });
    }

    /// Its blobs, which fill the disk the most, go with it. Its operations stay, so
    /// the next visit is quick.
    pub async fn close_idle(&self) {
        for (_, slot) in self.all_slots() {
            // One that is opening, which may take a while, isn't idle.
            let Ok(mut open) = slot.try_lock() else {
                continue;
            };
            let idle = open.as_ref().is_some_and(|open| {
                let viewer_count = locked(&open.viewer_count);
                viewer_count.watching == 0
                    && viewer_count
                        .nobody_since
                        .is_some_and(|since| since.elapsed() >= self.0.limits.close_node_after)
            });
            if !idle {
                continue;
            }
            let closing = open.take().expect("open");
            self.close(&closing).await;
        }
    }

    async fn close(&self, open: &OpenTool) {
        let network_id = open.node.tool().network_id();
        let tool_id = network_id.tool_id();
        // What it syncs next time is what its pages read then: the topics
        // of this visit's pages are let go, keeping what they hold.
        if let Ok(topics) = open.node.list_topics() {
            for topic in topics {
                let _ = open.node.unsubscribe_from_topic(&topic.id()).await;
            }
        }
        open.node.close().await;
        self.0.open_count.fetch_sub(1, Ordering::SeqCst);
        if let Err(error) = self.0.blobs.release_needed_blobs(network_id).await {
            tracing::warn!(%tool_id, %error, "its blobs could not be let go");
        }
        let _ = touch(&self.network_dir(network_id));
        tracing::info!(%tool_id, "closed");
    }

    pub async fn delete_tools_not_viewed_lately(&self) {
        let Ok(dirs) = std::fs::read_dir(&self.0.networks_dir) else {
            return;
        };
        let retention = self.0.limits.delete_data_after;
        for dir in dirs.flatten() {
            let Some(network_id) = dir.file_name().to_str().and_then(|name| name.parse().ok())
            else {
                continue;
            };
            let forgotten = last_viewed(&dir.path())
                .is_none_or(|viewed| viewed.elapsed().unwrap_or_default() >= retention);
            if forgotten {
                self.delete_tool_unless_open(network_id).await;
            }
        }
    }

    // Its slot stays: someone may be waiting on it to open the tool again,
    // and would open it in a slot nobody else sees.
    async fn delete_tool_unless_open(&self, network_id: NetworkId) {
        let tool_id = network_id.tool_id();
        let slot = self.slot(tool_id);
        // One that is opening is being looked at.
        let Ok(open) = slot.try_lock() else {
            return;
        };
        if open.is_none() {
            self.delete_tool_data(network_id).await;
            tracing::info!(%tool_id, "let go");
        }
    }

    /// The caller holds the network's slot, and its node is not open.
    async fn delete_tool_data(&self, network_id: NetworkId) {
        let tool_id = network_id.tool_id();
        locked(&self.0.known_bundles).retain(|_, known| known.network_id != network_id);
        if let Err(error) = self.0.blobs.forget_network(network_id).await {
            tracing::warn!(%tool_id, %error, "its blobs could not be let go");
        }
        if let Err(error) = std::fs::remove_dir_all(self.network_dir(network_id)) {
            tracing::warn!(%tool_id, %error, "its folder could not be removed");
        }
    }

    pub async fn close_all(&self) {
        for (_, slot) in self.all_slots() {
            if let Some(open) = slot.lock().await.take() {
                self.close(&open).await;
            }
        }
    }

    pub fn open_count(&self) -> usize {
        self.0.open_count.load(Ordering::SeqCst)
    }
}

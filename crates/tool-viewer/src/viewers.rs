//! The tools someone is looking at: a node of each tool's network, opened
//! for the first person to follow a link to it, closed a while after the
//! last one leaves, and let go of altogether once nobody has looked for a
//! week.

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

use tool::{BundleHash, NetworkId, Tool, ToolError};
use tool_frame::{FolderFile, FolderRequest};
use tool_node::{Blobs, Credentials, NewestVersionCheck, ToolNode, ToolNodeConfig, ToolNodeError};

use crate::{Config, Limits};

/// Touched each time the tool's node opens or closes: how long ago someone
/// last looked.
const LAST_VIEWED: &str = "last-viewed";
const LOOK_FOR_IDLE_EVERY: Duration = Duration::from_secs(30);
const LOOK_FOR_FORGOTTEN_EVERY: Duration = Duration::from_secs(60 * 60);

#[derive(thiserror::Error, Debug)]
pub enum ViewError {
    #[error("the tool could not be fetched: {0}")]
    Fetch(String),
    #[error("this is not a tool someone shared")]
    NotShared,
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

/// Who is looking at a tool right now, and since when nobody is.
#[derive(Default)]
struct Presence {
    watching: usize,
    nobody_since: Option<Instant>,
}

struct Open {
    node: Arc<ToolNode>,
    presence: Arc<Mutex<Presence>>,
}

// Each network is locked on its own: opening one, which may wait for its
// author's versions, holds up no other.
type Slot = Arc<tokio::sync::Mutex<Option<Open>>>;

/// Cheap to clone: every clone is the same viewers.
#[derive(Clone)]
pub struct OpenTools(Arc<Inner>);

struct Inner {
    blobs: Blobs,
    credentials: Credentials,
    relays: tool_node::Relays,
    iroh_relay: Option<tool_node::RelayUrl>,
    networks_dir: PathBuf,
    limits: Limits,
    slots: Mutex<HashMap<NetworkId, Slot>>,
    /// Which network each bundle a link named is of, once fetched.
    bundles: Mutex<HashMap<BundleHash, NetworkId>>,
    open: AtomicUsize,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().expect("never poisoned")
}

/// The viewer's key, made the first time: it signs nothing anyone reads,
/// so a new one is as good.
pub fn credentials_in(data_dir: &Path) -> io::Result<Credentials> {
    std::fs::create_dir_all(data_dir)?;
    let path = data_dir.join("credentials.json");
    if let Ok(stored) = std::fs::read(&path)
        && let Ok(credentials) = serde_json::from_slice(&stored)
    {
        return Ok(credentials);
    }
    let credentials = Credentials::generate();
    std::fs::write(&path, serde_json::to_vec(&credentials)?)?;
    Ok(credentials)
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

/// Someone looking at a tool: its node stays open while this is held.
pub struct Watching {
    pub node: Arc<ToolNode>,
    presence: Arc<Mutex<Presence>>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        let mut presence = locked(&self.presence);
        presence.watching -= 1;
        if presence.watching == 0 {
            presence.nobody_since = Some(Instant::now());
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
            iroh_relay: config.iroh_relay.clone(),
            networks_dir: config.data_dir.join("networks"),
            limits: config.limits.clone(),
            slots: Mutex::default(),
            bundles: Mutex::default(),
            open: AtomicUsize::new(0),
        })))
    }

    fn slot(&self, network: NetworkId) -> Slot {
        locked(&self.0.slots).entry(network).or_default().clone()
    }

    fn all_slots(&self) -> Vec<(NetworkId, Slot)> {
        locked(&self.0.slots)
            .iter()
            .map(|(network, slot)| (*network, slot.clone()))
            .collect()
    }

    fn network_dir(&self, network: NetworkId) -> PathBuf {
        self.0.networks_dir.join(network.to_string())
    }

    /// The node of the tool whose bundle a link names, opened for the first
    /// person to look: open for as long as what this gives is held, and a
    /// while after.
    pub async fn open_tool_for_viewer(&self, bundle: BundleHash) -> Result<Watching, ViewError> {
        let known = locked(&self.0.bundles).get(&bundle).copied();
        let (network, tool) = match known {
            Some(network) => (network, None),
            None => {
                let tool = self.fetch(bundle).await?;
                let network = tool.network_id();
                locked(&self.0.bundles).insert(bundle, network);
                (network, Some(tool))
            }
        };
        let slot = self.slot(network);
        let mut open = slot.lock().await;
        if open.is_none() {
            let tool = match tool {
                Some(tool) => tool,
                // Fetched before, maybe for another visit long gone.
                None => self.fetch(bundle).await?,
            };
            *open = Some(self.start(tool, bundle).await?);
        }
        let open = open.as_ref().expect("opened");
        let mut presence = locked(&open.presence);
        presence.watching += 1;
        presence.nobody_since = None;
        Ok(Watching {
            node: open.node.clone(),
            presence: open.presence.clone(),
        })
    }

    /// The tool the bundle makes, from this server's blobs or else the
    /// relay. Only a tool that names its author is anyone's to share.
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
        if !files.has_genesis() {
            return Err(ViewError::NotShared);
        }
        let compiled = tokio::task::spawn_blocking(move || files.compile());
        Ok(compiled.await.map_err(io::Error::other)??)
    }

    /// Opens the tool's node, once it is sure its author published this
    /// bundle, and on the author's newest version if it is another.
    async fn start(&self, tool: Tool, bundle: BundleHash) -> Result<Open, ViewError> {
        let limit = self.0.limits.open_tools;
        let counted = self
            .0
            .open
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |open| {
                (open < limit).then_some(open + 1)
            });
        if counted.is_err() {
            return Err(ViewError::Busy);
        }
        let started = self.start_counted(tool, bundle).await;
        if started.is_err() {
            self.0.open.fetch_sub(1, Ordering::SeqCst);
        }
        started
    }

    async fn start_counted(&self, tool: Tool, bundle: BundleHash) -> Result<Open, ViewError> {
        let network = tool.network_id();
        let synced_before = self.network_dir(network).exists();
        let node = self.open_node(Arc::new(tool), bundle).await?;
        let patience = self.0.limits.versions_patience;
        if !node
            .wait_until_author_published_bundle(bundle, patience)
            .await
        {
            node.close().await;
            // Anyone can hand the relay a bundle: one nobody published is
            // kept no longer than it took to find out. What was synced of the
            // network before stays: the relay may only have been slow.
            if !synced_before {
                self.delete_tool_data(network).await;
            }
            return Err(ViewError::NotPublished);
        }
        let node = match node.versions().check_newest_version(bundle).await? {
            NewestVersionCheck::Ready { tool, bundle } => {
                node.close().await;
                locked(&self.0.bundles).insert(bundle, network);
                self.open_node(tool, bundle).await?
            }
            NewestVersionCheck::Refused(reason) => {
                tracing::warn!(%network, %reason, "the newest version is refused");
                node
            }
            NewestVersionCheck::UpToDate | NewestVersionCheck::BundleNotArrivedYet => node,
        };
        tracing::info!(%network, "opened");
        Ok(Open {
            node: Arc::new(node),
            presence: Arc::default(),
        })
    }

    async fn open_node(&self, tool: Arc<Tool>, bundle: BundleHash) -> Result<ToolNode, ViewError> {
        let network = tool.network_id();
        let dir = self.network_dir(network);
        touch(&dir)?;
        // As on a device that has the tool installed.
        let blobs = &self.0.blobs;
        let (_, _kept) = blobs.put_bundle(tool.bundle()).await?;
        blobs.keep_running_bundle(network, bundle).await?;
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

    /// What the folder of a tool someone is looking at holds: its files, and
    /// the blobs of its topics in the open.
    pub async fn find(
        &self,
        network: NetworkId,
        request: &FolderRequest<'_>,
    ) -> Option<FolderFile> {
        let slot = locked(&self.0.slots).get(&network).cloned()?;
        let node = slot.lock().await.as_ref()?.node.clone();
        match request {
            FolderRequest::ToolApi | FolderRequest::ErrorReporter => None,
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

    /// Closes the nodes nobody has looked at for a while, and now and then
    /// lets go of the tools nobody looked at for long.
    pub fn start_closing_unused_tools(&self) {
        let viewers = self.clone();
        tokio::spawn(async move {
            let mut idle = tokio::time::interval(LOOK_FOR_IDLE_EVERY);
            let mut forgotten = tokio::time::interval(LOOK_FOR_FORGOTTEN_EVERY);
            loop {
                tokio::select! {
                    _ = idle.tick() => viewers.close_idle().await,
                    _ = forgotten.tick() => viewers.delete_tools_not_viewed_lately().await,
                }
            }
        });
    }

    /// Closes every node nobody has looked at for `limits.idle`. Its blobs,
    /// what fills the disk the most, go with it: the next node fetches them
    /// again. Its operations stay, so the next visit is quick.
    pub async fn close_idle(&self) {
        for (network, slot) in self.all_slots() {
            // One that is opening, which may take a while, isn't idle.
            let Ok(mut open) = slot.try_lock() else {
                continue;
            };
            let idle = open.as_ref().is_some_and(|open| {
                let presence = locked(&open.presence);
                presence.watching == 0
                    && presence
                        .nobody_since
                        .is_some_and(|since| since.elapsed() >= self.0.limits.idle)
            });
            if !idle {
                continue;
            }
            let closing = open.take().expect("open");
            self.close(network, &closing).await;
        }
    }

    async fn close(&self, network: NetworkId, open: &Open) {
        // What it syncs next time is what its pages read then: the topics
        // of this visit's pages are let go, keeping what they hold.
        if let Ok(topics) = open.node.list_topics() {
            for topic in topics {
                let _ = open.node.leave(&topic.id()).await;
            }
        }
        open.node.close().await;
        self.0.open.fetch_sub(1, Ordering::SeqCst);
        if let Err(error) = self.0.blobs.release_needed_blobs(network).await {
            tracing::warn!(%network, %error, "its blobs could not be let go");
        }
        let _ = touch(&self.network_dir(network));
        tracing::info!(%network, "closed");
    }

    /// Lets go of everything of each tool nobody has looked at for
    /// `limits.retention`.
    pub async fn delete_tools_not_viewed_lately(&self) {
        let Ok(dirs) = std::fs::read_dir(&self.0.networks_dir) else {
            return;
        };
        let retention = self.0.limits.retention;
        for dir in dirs.flatten() {
            let Some(network) = dir.file_name().to_str().and_then(|name| name.parse().ok()) else {
                continue;
            };
            let forgotten = last_viewed(&dir.path())
                .is_none_or(|viewed| viewed.elapsed().unwrap_or_default() >= retention);
            if forgotten {
                self.delete_tool_unless_open(network).await;
            }
        }
    }

    // Its slot stays: someone may be waiting on it to open the tool again,
    // and would open it in a slot nobody else sees.
    async fn delete_tool_unless_open(&self, network: NetworkId) {
        let slot = self.slot(network);
        // One that is opening is being looked at.
        let Ok(open) = slot.try_lock() else {
            return;
        };
        if open.is_none() {
            self.delete_tool_data(network).await;
            tracing::info!(%network, "let go");
        }
    }

    /// Everything kept of the network, whose node is not open: whoever
    /// discards holds its slot.
    async fn delete_tool_data(&self, network: NetworkId) {
        locked(&self.0.bundles).retain(|_, of| *of != network);
        if let Err(error) = self.0.blobs.forget_tool(network).await {
            tracing::warn!(%network, %error, "its blobs could not be let go");
        }
        if let Err(error) = std::fs::remove_dir_all(self.network_dir(network)) {
            tracing::warn!(%network, %error, "its folder could not be removed");
        }
    }

    /// Closes every node, as the viewer stops.
    pub async fn close_all(&self) {
        for (network, slot) in self.all_slots() {
            if let Some(open) = slot.lock().await.take() {
                self.close(network, &open).await;
            }
        }
    }

    /// How many tools' nodes are running.
    pub fn open_count(&self) -> usize {
        self.0.open.load(Ordering::SeqCst)
    }
}

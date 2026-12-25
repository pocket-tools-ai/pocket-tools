mod bridged_calls;
mod change_requests;
mod cloning;
mod editing;
mod networks;
mod versions;

use std::{
    collections::HashMap,
    fs, io,
    sync::{Arc, Mutex, MutexGuard, atomic::AtomicBool},
};

use serde::Serialize;
use tool::{Author, BlobHash, BundleError, FunctionHash, Manifest, NetworkId, Tool, ToolError};
use tool_node::{Blobs, RelayUrl, Relays, ShownBlob};

pub use bridged_calls::{
    AllowedForNow, BridgedCallError, BridgedCallPermissions, CallingTool, DecisionNeeded,
    PermissionsDecision, UndecidedCall,
};
pub use change_requests::{RequestBundles, ToolChangeRequests, VersionInfo};
pub use editing::EditOutcome;
pub use networks::{ToolEvent, ToolEventKind};
pub use versions::CheckedTool;

use crate::{
    app_node::{AppNode, AppNodeError, DecidedPermissions, PersonalOp, ToolRecord},
    changed::Changed,
    filesystem::FileSystem,
    sharing::SharingError,
    tools::{change_requests::KnownVersions, networks::Networks},
};

#[derive(thiserror::Error, Debug)]
pub enum ToolsError {
    #[error("{0} is not a tool on this device")]
    UnknownTool(NetworkId),
    #[error("tool {0} is not open")]
    NotOpen(NetworkId),
    #[error("the bundle this tool runs is not on this device")]
    NoBundle,
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    Bundle(#[from] BundleError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Node(#[from] AppNodeError),
    #[error(transparent)]
    Sharing(#[from] SharingError),
    #[error(transparent)]
    ToolNode(#[from] tool_node::ToolNodeError),
    #[error(transparent)]
    Store(#[from] tool_store::StoreError),
}

/// The tools on this device: the bundles they run, each compiled once, and the
/// record of them in the personal space.
/// Cheap to clone: every clone is the same tools.
#[derive(Clone)]
pub struct Tools {
    files: FileSystem,
    blobs: Blobs,
    node: Arc<AppNode>,
    relays: Option<Relays>,
    iroh_relay: Option<RelayUrl>,
    networks: Arc<Networks>,
    tool_events: tokio::sync::mpsc::UnboundedSender<ToolEvent>,
    compiled: Arc<Mutex<HashMap<NetworkId, Arc<Tool>>>>,
    /// One change to a tool's files or record at a time.
    changing: Arc<tokio::sync::Mutex<()>>,
    /// The versions and change requests this device knows of for each tool,
    /// also while its network is closed.
    known_versions: Arc<tokio::sync::watch::Sender<HashMap<NetworkId, KnownVersions>>>,
    catching_up: Arc<AtomicBool>,
    /// Told each time a tool's node has closed: the topics it follows may
    /// have changed while it ran.
    nodes_closed: Arc<tokio::sync::watch::Sender<()>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct InstalledTool {
    pub id: NetworkId,
    /// None when its files no longer make a tool: it is still listed, so
    /// that it can be deleted.
    pub manifest: Option<Manifest>,
    /// What it runs, until it moves to another version.
    pub bundle: tool::BundleHash,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub id: NetworkId,
    /// None when its files no longer make a tool.
    pub manifest: Option<Manifest>,
    /// This device made the tool: it answers change requests, and asks for
    /// none.
    pub is_author: bool,
}

/// Everything the interface shows of the tools comes from these: the
/// record of each in the personal space, and what each one's network last
/// said of its versions. Whatever differs between two of them is what
/// changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    records: Vec<ToolRecord>,
    decided_permissions: HashMap<(NetworkId, FunctionHash), DecidedPermissions>,
    known_versions: HashMap<NetworkId, KnownVersions>,
}

impl Snapshot {
    pub fn changed_since(&self, before: &Snapshot) -> Vec<Changed> {
        let mut changed = Vec::new();
        let mut tell = |change: Changed| {
            if !changed.contains(&change) {
                changed.push(change);
            }
        };
        // The list shows what each tool is called, from the files of the
        // version it runs.
        if self.records != before.records {
            tell(Changed::InstalledTools);
        }
        let record = |of: &Snapshot, tool_id: NetworkId| {
            of.records
                .iter()
                .find(|record| record.network_id == tool_id)
                .cloned()
        };
        for tool_id in self.records.iter().chain(&before.records) {
            let tool_id = tool_id.network_id;
            if record(self, tool_id) != record(before, tool_id) {
                tell(Changed::Tool { tool_id });
            }
        }
        let (now, then) = (&self.decided_permissions, &before.decided_permissions);
        for call in now.keys().chain(then.keys()) {
            if now.get(call) != then.get(call) {
                let (caller, _) = *call;
                tell(Changed::Tool { tool_id: caller });
            }
        }
        for &tool_id in self
            .known_versions
            .keys()
            .chain(before.known_versions.keys())
        {
            let (now, then) = (
                self.known_versions.get(&tool_id),
                before.known_versions.get(&tool_id),
            );
            if now == then {
                continue;
            }
            // Whether a request is behind `main` depends on the versions too.
            tell(Changed::ToolChangeRequests { tool_id });
            if now.map(|known| &known.versions) != then.map(|known| &known.versions) {
                tell(Changed::ToolVersions { tool_id });
            }
        }
        changed
    }
}

impl Tools {
    /// The tools, and what the networks of the open ones say from now on,
    /// for whoever shows them. `iroh_relay` is where tools' nodes reach
    /// each other over the internet.
    pub fn new(
        files: FileSystem,
        blobs: Blobs,
        node: Arc<AppNode>,
        relays: Option<Relays>,
        iroh_relay: Option<RelayUrl>,
    ) -> (Self, tokio::sync::mpsc::UnboundedReceiver<ToolEvent>) {
        // Without a limit: nothing an open tool's network says is dropped
        // on its way to whoever shows it, who only hands it on.
        let (sending, tool_events) = tokio::sync::mpsc::unbounded_channel();
        let tools = Tools {
            files,
            blobs,
            node,
            relays,
            iroh_relay,
            networks: Arc::default(),
            tool_events: sending,
            compiled: Arc::default(),
            changing: Arc::default(),
            known_versions: Arc::new(tokio::sync::watch::Sender::new(HashMap::new())),
            catching_up: Arc::default(),
            nodes_closed: Arc::new(tokio::sync::watch::Sender::new(())),
        };
        (tools, tool_events)
    }

    pub async fn get(&self, tool_id: NetworkId) -> Result<Arc<Tool>, ToolsError> {
        if let Some(tool) = locked(&self.compiled).get(&tool_id) {
            return Ok(tool.clone());
        }
        let bundle = self.bundle(tool_id).await?;
        // Compiling a tool loads each of its scripts: off the async threads, and
        // without holding up every other tool meanwhile.
        let tool = Arc::new(off_the_runtime(move || Ok(bundle.compile()?)).await?);
        locked(&self.compiled).insert(tool_id, tool.clone());
        Ok(tool)
    }

    /// The person's tools but `tool_id`, and but those whose files no longer
    /// make a tool.
    pub(crate) async fn tools_other_than(&self, tool_id: NetworkId) -> Vec<Arc<Tool>> {
        let mut other_tools = Vec::new();
        for record in self.recorded() {
            if record.network_id != tool_id {
                other_tools.extend(self.get(record.network_id).await.ok());
            }
        }
        other_tools
    }

    /// Removes the tool from this device, with its data and every blob it
    /// kept, but for those something else keeps.
    pub async fn uninstall(&self, tool_id: NetworkId) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        // As recorded, so a tool whose files no longer compile can still go.
        self.record(tool_id)?;
        locked(&self.compiled).remove(&tool_id);
        self.shut(tool_id).await;
        fs::remove_dir_all(self.files.network_dir(tool_id)?)?;
        self.node
            .publish(PersonalOp::ToolRemoved {
                network_id: tool_id,
            })
            .await?;
        self.blobs.forget_tool(tool_id).await?;
        Ok(())
    }

    /// The bundle the tool runs as a `.tool` file: the zip of its files, to
    /// carry it outside the app.
    pub async fn zip(&self, tool_id: NetworkId) -> Result<Vec<u8>, ToolsError> {
        Ok(self.bundle(tool_id).await?.to_zip()?)
    }

    /// The bundle the tool runs.
    pub async fn bundle(&self, tool_id: NetworkId) -> Result<tool::ToolBundle, ToolsError> {
        let record = self.record(tool_id)?;
        self.blobs
            .read_bundle(record.bundle_hash)
            .await?
            .ok_or(ToolsError::NoBundle)
    }

    pub async fn installed_tools(&self) -> Vec<InstalledTool> {
        let mut installed = Vec::new();
        for record in self.recorded() {
            installed.push(InstalledTool {
                id: record.network_id,
                manifest: self.blobs.manifest(record.bundle_hash).await,
                bundle: record.bundle_hash,
            });
        }
        installed
    }

    /// For each installed tool, the topics this device follows in it, read
    /// without opening any.
    #[cfg(mobile)]
    pub fn followed_topics(&self) -> Result<HashMap<NetworkId, Vec<tool::TopicId>>, ToolsError> {
        let mut followed = HashMap::new();
        for record in self.recorded() {
            let dir = self.files.network_dir(record.network_id)?;
            followed.insert(record.network_id, tool_node::subscribed_topics_in(&dir)?);
        }
        Ok(followed)
    }

    #[cfg(mobile)]
    pub fn nodes_closed(&self) -> tokio::sync::watch::Receiver<()> {
        self.nodes_closed.subscribe()
    }

    pub async fn tool_info(&self, tool_id: NetworkId) -> Result<ToolInfo, ToolsError> {
        let record = self.record(tool_id)?;
        let is_author = match self.get(tool_id).await {
            Ok(tool) => self.is_author(&tool)?,
            // Its files no longer make a tool: it is only there to delete.
            Err(_) => false,
        };
        Ok(ToolInfo {
            id: tool_id,
            manifest: self.blobs.manifest(record.bundle_hash).await,
            is_author,
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            records: self.recorded(),
            decided_permissions: self.node.personal().borrow().decided_permissions.clone(),
            known_versions: self.known_versions.borrow().clone(),
        }
    }

    /// What changes from now on, each time it does: a tool is installed,
    /// moves to another version or goes, here or on another of the
    /// person's devices, or a tool's network hears of its versions and
    /// change requests.
    pub fn changes(&self) -> impl futures::Stream<Item = Vec<Changed>> + Send + use<> {
        let tools = self.clone();
        let mut personal = self.node.personal();
        let mut known_versions = self.known_versions.subscribe();
        let mut before = self.snapshot();
        async_stream::stream! {
            loop {
                tokio::select! {
                    changed = personal.changed() => if changed.is_err() { break },
                    changed = known_versions.changed() => if changed.is_err() { break },
                }
                let now = tools.snapshot();
                let changed = now.changed_since(&before);
                before = now;
                if !changed.is_empty() {
                    yield changed;
                }
            }
        }
    }

    pub(crate) fn recorded(&self) -> Vec<ToolRecord> {
        self.node.personal().borrow().tools.clone()
    }

    fn record(&self, tool_id: NetworkId) -> Result<ToolRecord, ToolsError> {
        self.installed(tool_id)
            .ok_or(ToolsError::UnknownTool(tool_id))
    }

    fn installed(&self, tool_id: NetworkId) -> Option<ToolRecord> {
        let personal = self.node.personal();
        let record = personal
            .borrow()
            .tools
            .iter()
            .find(|record| record.network_id == tool_id)
            .cloned();
        record
    }

    /// This device's key: who it is in every tool, and the author of the
    /// tools it makes.
    pub(crate) fn me(&self) -> Result<Author, ToolsError> {
        Ok(tool_node::author(
            &self.files.credentials()?.verifying_key(),
        ))
    }

    /// Whether this device made the tool, and so alone publishes its
    /// versions.
    pub(crate) fn is_author(&self, tool: &Tool) -> Result<bool, ToolsError> {
        let me = self.me()?;
        Ok(tool.genesis().author == me)
    }

    async fn save_record(&self, record: ToolRecord) -> Result<(), ToolsError> {
        // The record must never name a bundle the device could lose.
        self.blobs.persist().await?;
        self.node.publish(PersonalOp::ToolInstalled(record)).await?;
        Ok(())
    }

    /// A blob of the tool, as it shows it: through its node, which reads
    /// private ones, and knows of no other tool's.
    pub async fn tool_blob(&self, tool_id: NetworkId, blob: &BlobHash) -> Option<ShownBlob> {
        let tool = self.get(tool_id).await.ok()?;
        let shown = self.with_node(tool, async |node| node.read_blob(blob).await);
        shown.await.ok()?.ok()?
    }

    /// The tool's icon, straight from the bundle it runs.
    pub async fn tool_icon(&self, tool_id: NetworkId) -> Option<Vec<u8>> {
        let record = self.record(tool_id).ok()?;
        self.blobs.icon(record.bundle_hash).await
    }

    /// One of the files the tool's page is made of, by its path there,
    /// straight from the bundle it runs: showing a tool needs its files, not
    /// its rules compiled.
    pub async fn tool_file(&self, tool_id: NetworkId, path: &str) -> Option<Vec<u8>> {
        let record = self.record(tool_id).ok()?;
        self.blobs.ui_file(record.bundle_hash, path).await
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ToolsError> + Send + 'static,
) -> Result<T, ToolsError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ToolsError::Io(io::Error::other(error)))?
}

#[cfg(test)]
pub(crate) mod test_device;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::test_device::{Device, MemRelay, record, shopping_list, told};

    #[tokio::test(flavor = "multi_thread")]
    async fn the_installed_tools_are_listed_with_their_names_and_icons() {
        let relay = MemRelay::default();
        let marta = Device::new(&relay).await;
        let mut changes = Box::pin(marta.tools.changes());
        assert_eq!(marta.tools.installed_tools().await, Vec::new());

        let compra = marta.create(shopping_list()).await;

        let manifest = Some(Manifest {
            name: "Compra".to_string(),
            icon: "icon.svg".to_string(),
        });
        let listed = InstalledTool {
            id: compra,
            manifest: manifest.clone(),
            bundle: record(&marta, compra).bundle_hash,
        };
        assert_eq!(marta.tools.installed_tools().await, vec![listed]);
        let about = ToolInfo {
            id: compra,
            manifest,
            is_author: true,
        };
        assert_eq!(marta.tools.tool_info(compra).await.unwrap(), about);
        told(
            &mut changes,
            &[
                Changed::InstalledTools,
                Changed::Tool { tool_id: compra },
                Changed::ToolVersions { tool_id: compra },
            ],
        )
        .await;
        marta.close().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn what_a_change_did_is_what_differs_before_and_after_it() {
        let relay = MemRelay::default();
        let marta = Device::new(&relay).await;
        let compra = marta.create(shopping_list()).await;
        let mercat = marta.create(shopping_list()).await;

        let before = marta.tools.snapshot();
        let renamed = shopping_list().ui("index.html", "<h1>Compra</h1>");
        marta.tools.edit(compra, renamed.bundle()).await.unwrap();
        let changed = marta.tools.snapshot().changed_since(&before);
        for expected in [
            Changed::InstalledTools,
            Changed::Tool { tool_id: compra },
            Changed::ToolVersions { tool_id: compra },
            Changed::ToolChangeRequests { tool_id: compra },
        ] {
            assert!(
                changed.contains(&expected),
                "{expected:?} is not in {changed:?}"
            );
        }
        assert_eq!(changed.len(), 4, "{changed:?}");

        let before = marta.tools.snapshot();
        marta.tools.uninstall(mercat).await.unwrap();
        assert_eq!(
            marta.tools.snapshot().changed_since(&before),
            vec![Changed::InstalledTools, Changed::Tool { tool_id: mercat }]
        );
        marta.close().await;
    }

    #[test]
    fn a_broken_tool_is_refused_with_what_is_wrong() {
        let files = shopping_list().validate(
            "items",
            "add-item",
            "export function validate(op { return true; }",
        );
        let refused = files.bundle().compile();
        assert!(
            matches!(&refused, Err(ToolError(problems))
                if problems[0].file == "rules/topics/items/ops/add-item/validate.js"),
            "{refused:?}"
        );
    }
}

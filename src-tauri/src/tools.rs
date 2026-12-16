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
use tool::{Author, BlobHash, BundleError, MANIFEST_PATH, Manifest, NetworkId, Tool, ToolError};
use tool_node::{Blobs, RelayUrl, Relays, ShownBlob};

pub use change_requests::{RequestBundles, ToolChangeRequests};
pub use editing::EditOutcome;

use crate::{
    app_node::{AppNode, AppNodeError, PersonalOp, ToolRecord},
    filesystem::FileSystem,
    sharing::SharingError,
    tools::networks::{AnnounceMembersChanged, AnnounceNewOperations, DeliverEphemeral, Networks},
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
    Store(#[from] tool_node::StoreError),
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
    networks: Arc<tokio::sync::Mutex<Networks>>,
    deliver_ephemeral: DeliverEphemeral,
    announce_new_operations: AnnounceNewOperations,
    announce_members_changed: AnnounceMembersChanged,
    compiled: Arc<Mutex<HashMap<NetworkId, Arc<Tool>>>>,
    /// One change to a tool's files or record at a time.
    changing: Arc<tokio::sync::Mutex<()>>,
    /// What each tool's network last said about its change requests.
    change_requests: Arc<tokio::sync::watch::Sender<HashMap<NetworkId, change_requests::Heard>>>,
    catching_up: Arc<AtomicBool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct InstalledTool {
    pub id: NetworkId,
    /// None when its files no longer make a tool: it is still listed, so
    /// that it can be deleted.
    pub manifest: Option<Manifest>,
}

pub struct ToolsParts {
    pub files: FileSystem,
    pub blobs: Blobs,
    pub node: Arc<AppNode>,
    pub relays: Option<Relays>,
    /// Where tools' nodes reach each other over the internet.
    pub iroh_relay: Option<RelayUrl>,
    pub deliver_ephemeral: DeliverEphemeral,
    pub announce_new_operations: AnnounceNewOperations,
    pub announce_members_changed: AnnounceMembersChanged,
}

impl Tools {
    pub fn new(parts: ToolsParts) -> Self {
        Tools {
            files: parts.files,
            blobs: parts.blobs,
            node: parts.node,
            relays: parts.relays,
            iroh_relay: parts.iroh_relay,
            networks: Arc::default(),
            deliver_ephemeral: parts.deliver_ephemeral,
            announce_new_operations: parts.announce_new_operations,
            announce_members_changed: parts.announce_members_changed,
            compiled: Arc::default(),
            changing: Arc::default(),
            change_requests: Arc::new(tokio::sync::watch::Sender::new(HashMap::new())),
            catching_up: Arc::default(),
        }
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

    /// Removes the tool from this device, with its data and every blob it
    /// kept, but for those something else keeps.
    pub async fn uninstall(&self, tool_id: NetworkId) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        self.release(tool_id).await;
        // As recorded, so a tool whose files no longer compile can still go.
        self.record(tool_id)?;
        locked(&self.compiled).remove(&tool_id);
        // Its databases are in use until its node has delivered and closed.
        self.closed(tool_id).await;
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

    /// Now, and each time a tool is installed, moves to another version or
    /// goes.
    pub fn watch_installed(
        &self,
    ) -> impl futures::Stream<Item = Vec<InstalledTool>> + Send + use<> {
        let tools = self.clone();
        let mut personal = self.node.personal();
        async_stream::stream! {
            loop {
                let records = personal.borrow_and_update().tools.clone();
                let mut installed = Vec::with_capacity(records.len());
                for record in records {
                    installed.push(InstalledTool {
                        id: record.network_id,
                        manifest: tools.manifest(&record).await,
                    });
                }
                yield installed;
                if personal.changed().await.is_err() {
                    break;
                }
            }
        }
    }

    async fn manifest(&self, record: &ToolRecord) -> Option<Manifest> {
        let written = self
            .blobs
            .bundle_file(record.bundle_hash, MANIFEST_PATH)
            .await?;
        serde_json::from_slice(&written).ok()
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
        Ok(tool.genesis().is_some_and(|genesis| genesis.author == me))
    }

    async fn save_record(&self, record: ToolRecord) -> Result<(), ToolsError> {
        // The record must never name a bundle the device could lose.
        self.blobs.persist().await?;
        self.node.publish(PersonalOp::ToolInstalled(record)).await?;
        Ok(())
    }

    /// A blob the tool shows, through the node of the tool on show, which
    /// reads private ones: a tool shows blobs while it is open.
    pub async fn tool_blob(&self, tool_id: NetworkId, blob: &BlobHash) -> Option<ShownBlob> {
        let node = self.node(tool_id).await.ok()?;
        node.blobs().read(blob).await.ok()?
    }

    /// A blob on this device, as it is stored.
    pub async fn device_blob(&self, blob: &BlobHash) -> Option<Vec<u8>> {
        self.blobs.read(blob).await
    }

    /// One file of the bundle the tool runs, straight from its bundle:
    /// showing a tool needs its files, not its rules compiled.
    pub async fn tool_file(&self, tool_id: NetworkId, path: &str) -> Option<Vec<u8>> {
        let record = self.record(tool_id).ok()?;
        self.blobs.bundle_file(record.bundle_hash, path).await
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

const MAX_NAME_CHARS: usize = 80;

pub(crate) fn kept_name(typed: &str) -> Option<String> {
    let name: String = typed.trim().chars().take(MAX_NAME_CHARS).collect();
    (!name.is_empty()).then_some(name)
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
    use futures::StreamExt;

    use super::*;
    use crate::tools::test_device::{Device, MemRelay, bundle, shopping_list};

    #[tokio::test(flavor = "multi_thread")]
    async fn the_installed_tools_are_listed_with_their_names_and_icons() {
        let relay = MemRelay::default();
        let marta = Device::new(&relay).await;
        let mut installed = Box::pin(marta.tools.watch_installed());
        assert_eq!(installed.next().await.unwrap(), Vec::new());

        let compra = marta.create(shopping_list("Compra")).await;

        let listed = InstalledTool {
            id: compra,
            manifest: Some(Manifest {
                name: "Compra".to_string(),
                icon: "icon.svg".to_string(),
            }),
        };
        assert_eq!(installed.next().await.unwrap(), vec![listed]);
        marta.close().await;
    }

    #[test]
    fn a_broken_tool_is_refused_with_what_is_wrong() {
        let mut files = shopping_list("Compra");
        files.insert(
            "topics/items/ops/add-item/validate.js".to_string(),
            b"export function validate(op { return true; }".to_vec(),
        );
        let refused = bundle(files).compile();
        assert!(
            matches!(&refused, Err(ToolError(problems))
                if problems[0].file == "topics/items/ops/add-item/validate.js"),
            "{refused:?}"
        );
    }
}

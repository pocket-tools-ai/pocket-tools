mod change_requests;
mod cloning;
mod editing;
mod networks;
mod versions;

use std::{
    collections::HashMap,
    fs, io,
    sync::{Arc, Mutex, MutexGuard, atomic::AtomicBool},
    time::Duration,
};

use tool::{Author, BlobHash, BundleError, NetworkId, Tool, ToolError};
use tool_node::{Blobs, RelayUrl, Relays};

pub use change_requests::{RequestBundles, ToolChangeRequests};
pub use editing::EditOutcome;

use crate::{
    app_node::{AppNode, AppNodeError, PersonalOp, ToolRecord},
    filesystem::FileSystem,
    sharing::SharingError,
    tool_protocol::{ShownBlob, ToolBlobs},
    tools::networks::{AnnounceMembersChanged, AnnounceNewOperations, DeliverEphemeral, Networks},
};

/// How long the personal space may take to show a record just published.
const RECORD_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(thiserror::Error, Debug)]
pub enum ToolsError {
    #[error("{0} is not a tool on this device")]
    UnknownTool(String),
    #[error("tool {0} is not open")]
    NotOpen(String),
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
    compiled: Arc<Mutex<HashMap<String, Arc<Tool>>>>,
    /// One change to a tool's files or record at a time.
    changing: Arc<tokio::sync::Mutex<()>>,
    /// What each tool's network last said about its change requests.
    change_requests: Arc<tokio::sync::watch::Sender<HashMap<String, change_requests::Heard>>>,
    catching_up: Arc<AtomicBool>,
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

    pub async fn get(&self, tool_id: &str) -> Result<Arc<Tool>, ToolsError> {
        if let Some(tool) = locked(&self.compiled).get(tool_id) {
            return Ok(tool.clone());
        }
        let bundle = self.bundle(tool_id).await?;
        // Compiling a tool loads each of its scripts: off the async threads, and
        // without holding up every other tool meanwhile.
        let tool = Arc::new(off_the_runtime(move || Ok(bundle.compile()?)).await?);
        locked(&self.compiled).insert(tool_id.to_string(), tool.clone());
        Ok(tool)
    }

    /// Removes the tool from this device, with its data and every blob it
    /// kept, but for those something else keeps.
    pub async fn uninstall(&self, tool_id: &str) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        self.release(tool_id).await;
        // As recorded, so a tool whose files no longer compile can still go.
        let removed = self.record(tool_id)?;
        locked(&self.compiled).remove(tool_id);
        // Its databases are in use until its node has delivered and closed.
        let network = removed.network_id;
        self.closed(network).await;
        fs::remove_dir_all(self.files.network_dir(tool_id)?)?;
        self.node
            .publish(PersonalOp::ToolRemoved {
                network_id: network,
            })
            .await?;
        let mut personal = self.node.personal();
        let _ = tokio::time::timeout(
            RECORD_TIMEOUT,
            personal
                .wait_for(|personal| personal.tools.iter().all(|tool| tool.network_id != network)),
        )
        .await;
        self.blobs.forget_tool(network).await?;
        Ok(())
    }

    /// The bundle the tool runs as a `.tool` file: the zip of its files, to
    /// carry it outside the app.
    pub async fn zip(&self, tool_id: &str) -> Result<Vec<u8>, ToolsError> {
        Ok(self.bundle(tool_id).await?.to_zip()?)
    }

    /// The bundle the tool runs.
    pub async fn bundle(&self, tool_id: &str) -> Result<tool::ToolBundle, ToolsError> {
        let record = self.record(tool_id)?;
        self.blobs
            .read_bundle(record.bundle_hash)
            .await?
            .ok_or(ToolsError::NoBundle)
    }

    pub(crate) fn recorded(&self) -> Vec<ToolRecord> {
        self.node.personal().borrow().tools.clone()
    }

    fn record(&self, tool_id: &str) -> Result<ToolRecord, ToolsError> {
        self.installed(network_of(tool_id)?)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))
    }

    fn installed(&self, network: NetworkId) -> Option<ToolRecord> {
        let personal = self.node.personal();
        let record = personal
            .borrow()
            .tools
            .iter()
            .find(|record| record.network_id == network)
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

    /// Writes the record to the personal space, and waits until it shows, so
    /// whatever reads it next reads this one.
    async fn save_record(&self, record: ToolRecord) -> Result<(), ToolsError> {
        // The record must never name a bundle the device could lose.
        self.blobs.persist().await?;
        self.node
            .publish(PersonalOp::ToolInstalled(record.clone()))
            .await?;
        let mut personal = self.node.personal();
        let shown = tokio::time::timeout(
            RECORD_TIMEOUT,
            personal.wait_for(|personal| personal.tools.contains(&record)),
        )
        .await;
        match shown {
            Ok(Ok(_)) => Ok(()),
            _ => Err(ToolsError::Refused(
                "the record of the tool could not be saved".to_string(),
            )),
        }
    }
}

impl ToolBlobs for Tools {
    /// Through the node of the tool on show: a tool shows blobs while it is
    /// open.
    async fn tool_blob(&self, tool_id: &str, blob: &BlobHash) -> Option<ShownBlob> {
        let node = self.node(tool_id).await.ok()?;
        let shown = node.blobs().read(blob).await.ok()??;
        Some((shown.bytes, shown.mime))
    }

    async fn device_blob(&self, blob: &BlobHash) -> Option<Vec<u8>> {
        self.blobs.read(blob).await
    }

    /// Straight from its bundle: showing a tool needs its files, not its
    /// rules compiled.
    async fn tool_file(&self, tool_id: &str, path: &str) -> Option<Vec<u8>> {
        let record = self.record(tool_id).ok()?;
        self.blobs.bundle_file(record.bundle_hash, path).await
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

/// A tool's id is its network's, written as hex. Ids come from the frontend
/// and from URLs, and name folders: nothing else gets through.
fn network_of(tool_id: &str) -> Result<NetworkId, ToolsError> {
    tool_id
        .parse()
        .map_err(|_| ToolsError::UnknownTool(tool_id.to_string()))
}

#[cfg(test)]
pub(crate) mod test_device;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::test_device::{bundle, shopping_list};

    #[test]
    fn a_tool_id_is_a_network_and_nothing_else() {
        assert!(matches!(
            network_of("../credentials.json"),
            Err(ToolsError::UnknownTool(_))
        ));
    }

    #[test]
    fn a_broken_tool_is_refused_with_what_is_wrong() {
        let mut bundle = bundle(shopping_list("Compra"));
        bundle
            .edit(
                "topics/items/ops/add-item/validate.js",
                "export function validate(op)",
                "export function validate(op",
            )
            .unwrap();
        let refused = bundle.compile();
        assert!(
            matches!(&refused, Err(ToolError(problems))
                if problems[0].file == "topics/items/ops/add-item/validate.js"),
            "{refused:?}"
        );
    }
}

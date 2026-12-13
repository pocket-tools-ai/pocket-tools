mod cloning;
mod editing;
mod networks;
mod versions;

use std::{
    collections::HashMap,
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use tool::{BlobHash, BundleError, NetworkId, Tool, ToolBundle, ToolError};

pub use editing::{ChangeRequestInfo, EditOutcome};

use crate::{
    app_node::{AppNode, AppNodeError, PersonalOp, ToolRecord},
    blobs::Blobs,
    filesystem::FileSystem,
    sharing::{Sharing, SharingError},
    tool_protocol::{ShownBlob, ToolBlobs},
    tools::networks::{DeliverEphemeral, Networks},
};

/// How long the personal space may take to show a record just published.
const RECORD_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(thiserror::Error, Debug)]
pub enum ToolsError {
    #[error("{0} is not a tool on this device")]
    UnknownTool(String),
    #[error("tool {0} is not open")]
    NotOpen(String),
    #[error("the zip this tool runs is not on this device")]
    NoZip,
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
    Store(#[from] tool_node::NodeError),
}

/// The tools on this device: their folders, each compiled once, the zips they
/// run, and the record of them in the personal space.
/// Cheap to clone: every clone is the same tools.
#[derive(Clone)]
pub struct Tools {
    files: FileSystem,
    blobs: Blobs,
    node: Arc<AppNode>,
    sharing: Sharing,
    mailbox_url: Option<String>,
    networks: Arc<tokio::sync::Mutex<Networks>>,
    deliver_ephemeral: DeliverEphemeral,
    compiled: Arc<Mutex<HashMap<String, Arc<Tool>>>>,
    /// One change to a tool's files or record at a time.
    changing: Arc<tokio::sync::Mutex<()>>,
}

pub struct ToolsParts {
    pub files: FileSystem,
    pub blobs: Blobs,
    pub node: Arc<AppNode>,
    pub sharing: Sharing,
    pub mailbox_url: Option<String>,
    pub deliver_ephemeral: DeliverEphemeral,
}

impl Tools {
    pub fn new(parts: ToolsParts) -> Self {
        Tools {
            files: parts.files,
            blobs: parts.blobs,
            node: parts.node,
            sharing: parts.sharing,
            mailbox_url: parts.mailbox_url,
            networks: Arc::default(),
            deliver_ephemeral: parts.deliver_ephemeral,
            compiled: Arc::default(),
            changing: Arc::default(),
        }
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<Tool>, ToolsError> {
        if let Some(tool) = locked(&self.compiled).get(tool_id) {
            return Ok(tool.clone());
        }
        // Compiling a tool loads each of its scripts: off the async threads, and
        // without holding up every other tool meanwhile.
        let files = self.files.clone();
        let id = tool_id.to_string();
        let tool = Arc::new(off_the_runtime(move || load(&files, &id)).await?);
        locked(&self.compiled).insert(tool_id.to_string(), tool.clone());
        Ok(tool)
    }

    /// Removes the tool from this device, with its data and its zip: each
    /// tool has a network and a zip of its own.
    pub async fn uninstall(&self, tool_id: &str) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        self.release(tool_id).await;
        // As recorded, so a tool whose files no longer compile can still go.
        let removed = self.record(tool_id)?;
        fs::remove_dir_all(tool_dir(&self.files, tool_id)?)?;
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
        self.blobs.forget(&removed.bundle_hash).await?;
        Ok(())
    }

    /// The zip the tool runs.
    pub async fn zip(&self, tool_id: &str) -> Result<Vec<u8>, ToolsError> {
        let record = self.record(tool_id)?;
        self.blobs
            .read(&record.bundle_hash)
            .await
            .ok_or(ToolsError::NoZip)
    }

    #[cfg(test)]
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
    pub(crate) fn me(&self) -> Result<String, ToolsError> {
        Ok(self.files.credentials()?.verifying_key().to_hex())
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

    /// Replaces the tool's files with `tool`'s, which this device keeps
    /// compiled from now on.
    fn replace_files(&self, tool_id: &str, tool: Arc<Tool>) -> Result<(), ToolsError> {
        let dir = tool_dir(&self.files, tool_id)?;
        let incoming = dir.with_extension("incoming");
        let outgoing = dir.with_extension("outgoing");
        let _ = fs::remove_dir_all(&incoming);
        let _ = fs::remove_dir_all(&outgoing);
        tool.bundle().write_to_dir(&incoming)?;
        if dir.exists() {
            fs::rename(&dir, &outgoing)?;
        }
        fs::rename(&incoming, &dir)?;
        let _ = fs::remove_dir_all(&outgoing);
        locked(&self.compiled).insert(tool_id.to_string(), tool);
        Ok(())
    }
}

impl ToolBlobs for Tools {
    /// Through the node of the tool on show: a tool shows blobs while it is
    /// open.
    async fn tool_blob(&self, tool_id: &str, blob: &BlobHash) -> Option<ShownBlob> {
        let node = self.node(tool_id).await.ok()?;
        let shown = node.blob(blob).await.ok()??;
        Some((shown.bytes, shown.mime))
    }

    async fn device_blob(&self, blob: &BlobHash) -> Option<Vec<u8>> {
        self.blobs.read(blob).await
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
/// and from URLs, and become folder names: nothing else gets through.
fn network_of(tool_id: &str) -> Result<NetworkId, ToolsError> {
    tool_id
        .parse()
        .map_err(|_| ToolsError::UnknownTool(tool_id.to_string()))
}

pub fn tool_dir(files: &FileSystem, tool_id: &str) -> Result<PathBuf, ToolsError> {
    network_of(tool_id)?;
    Ok(files.tools_dir().join(tool_id))
}

/// Writes the tool's files into the folder its id names; gives the id.
fn write(files: &FileSystem, tool: &Tool) -> Result<String, ToolsError> {
    let id = tool.network_id().to_string();
    tool.bundle().write_to_dir(&tool_dir(files, &id)?)?;
    Ok(id)
}

fn load(files: &FileSystem, tool_id: &str) -> Result<Tool, ToolsError> {
    let dir = tool_dir(files, tool_id)?;
    if !dir.is_dir() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(ToolBundle::from_dir(&dir)?.compile()?)
}

#[cfg(test)]
pub(crate) mod test_device;

#[cfg(test)]
pub(crate) use test_device::installed_for_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_id_cannot_point_outside_the_tools_folder() {
        let (_folder, files) = FileSystem::temporary();
        assert!(matches!(
            tool_dir(&files, "../credentials.json"),
            Err(ToolsError::UnknownTool(_))
        ));
    }

    #[test]
    fn a_broken_tool_is_refused_with_what_is_wrong() {
        let (_folder, files) = FileSystem::temporary();
        let sound = installed_for_tests(&files, "Compra");
        let mut bundle = load(&files, &sound).unwrap().bundle().clone();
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

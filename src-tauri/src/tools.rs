mod networks;
mod versions;

use std::{
    collections::HashMap,
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use tokio::task::JoinHandle;
use tool::{BundleError, Tool, ToolBundle, ToolError};

pub use versions::PendingInstall;
#[cfg(test)]
pub use versions::UpdateOutcome;

use crate::{
    app_node::{AppNode, AppNodeError, PersonalOp, ToolRecord},
    blobs::Blobs,
    filesystem::FileSystem,
    sharing::{Sharing, SharingError},
    tools::networks::{DeliverEphemeral, Networks},
};

/// How long the personal space may take to show a record just published.
const RECORD_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(thiserror::Error, Debug)]
pub enum ToolsError {
    #[error("{0} is not a tool on this device")]
    UnknownTool(String),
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
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Node(#[from] AppNodeError),
    #[error(transparent)]
    Sharing(#[from] SharingError),
    #[error(transparent)]
    ToolNode(#[from] tool_node::ToolNodeError),
    #[error(transparent)]
    Store(#[from] tool_node::NodeError),
}

impl From<crate::commands::CommandError> for ToolsError {
    fn from(error: crate::commands::CommandError) -> Self {
        ToolsError::Refused(error.into_message())
    }
}

/// What the interface hears when a newer version of an open tool is ready.
pub const UPDATE_READY_EVENT: &str = "tool-update-ready";

/// Tells the interface that a newer version of an open tool is ready: the id
/// of the tool, which takes it when it is closed and opened again.
pub type AnnounceUpdate = Arc<dyn Fn(&str) + Send + Sync>;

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
    announce_update: AnnounceUpdate,
    compiled: Arc<Mutex<HashMap<String, Arc<Tool>>>>,
    /// The tasks that watch each open tool's versions for newer ones.
    watchers: Arc<Mutex<HashMap<String, JoinHandle<()>>>>,
    /// Newer versions fetched and checked while their tool was open, which
    /// it moves to once closed.
    ready_updates: Arc<Mutex<HashMap<String, versions::ReadyUpdate>>>,
    /// Versions this device looked at and can't move to, so it does not
    /// fetch them again each time something arrives.
    refused_versions: Arc<Mutex<std::collections::HashSet<String>>>,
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
    pub announce_update: AnnounceUpdate,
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
            announce_update: parts.announce_update,
            compiled: Arc::default(),
            watchers: Arc::default(),
            ready_updates: Arc::default(),
            refused_versions: Arc::default(),
            changing: Arc::default(),
        }
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<Tool>, ToolsError> {
        if let Some(tool) = locked(&self.compiled).get(tool_id) {
            return Ok(tool.clone());
        }
        // Compiling a tool plays its scenarios: off the async threads, and
        // without holding up every other tool meanwhile.
        let files = self.files.clone();
        let id = tool_id.to_string();
        let tool = Arc::new(off_the_runtime(move || load(&files, &id)).await?);
        locked(&self.compiled).insert(tool_id.to_string(), tool.clone());
        Ok(tool)
    }

    /// Removes the tool from this device. Its data goes with it, and so does
    /// its zip with the last tool that runs it.
    pub async fn uninstall(&self, tool_id: &str) -> Result<(), ToolsError> {
        let _changing = self.changing.lock().await;
        self.release(tool_id).await;
        locked(&self.ready_updates).remove(tool_id);
        let installed = self.recorded();
        // As recorded, so a tool whose files no longer compile can still go.
        let removed = installed
            .iter()
            .find(|tool| tool.tool_id == tool_id)
            .cloned()
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let others: Vec<&ToolRecord> = installed
            .iter()
            .filter(|other| other.tool_id != tool_id)
            .collect();
        fs::remove_dir_all(tool_dir(&self.files, tool_id)?)?;
        locked(&self.compiled).remove(tool_id);
        if !others
            .iter()
            .any(|other| other.network_id == removed.network_id)
        {
            // Its databases are in use until its node has delivered and closed.
            self.closed(&removed.network_id).await;
            fs::remove_dir_all(self.files.network_dir(&removed.network_id)?)?;
        }
        self.node
            .publish(PersonalOp::ToolRemoved {
                tool_id: tool_id.to_string(),
            })
            .await?;
        let mut personal = self.node.personal();
        let _ = tokio::time::timeout(
            RECORD_TIMEOUT,
            personal.wait_for(|personal| personal.tools.iter().all(|tool| tool.tool_id != tool_id)),
        )
        .await;
        if !others
            .iter()
            .any(|other| other.bundle_hash == removed.bundle_hash)
        {
            self.blobs.forget(&removed.bundle_hash).await?;
        }
        Ok(())
    }

    /// The zip the tool runs.
    pub async fn zip(&self, tool_id: &str) -> Result<Vec<u8>, ToolsError> {
        let record = self
            .record(tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        self.blobs
            .read(&record.bundle_hash)
            .await
            .ok_or(ToolsError::NoZip)
    }

    fn recorded(&self) -> Vec<ToolRecord> {
        self.node.personal().borrow().tools.clone()
    }

    fn record(&self, tool_id: &str) -> Option<ToolRecord> {
        self.recorded()
            .into_iter()
            .find(|record| record.tool_id == tool_id)
    }

    /// This device's key: who it is in every tool, and the author of the
    /// tools it makes.
    fn me(&self) -> Result<String, ToolsError> {
        Ok(self.files.credentials()?.verifying_key().to_hex())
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
    /// compiled from now on. The tool must not be open.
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

/// Tool ids come from the frontend and from URLs, and become folder names.
pub fn tool_dir(files: &FileSystem, tool_id: &str) -> Result<PathBuf, ToolsError> {
    if uuid::Uuid::parse_str(tool_id).is_err() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(files.tools_dir().join(tool_id))
}

/// Writes the tool's files into a folder of its own; gives the new tool's id.
fn write(files: &FileSystem, tool: &Tool) -> Result<String, ToolsError> {
    let id = uuid::Uuid::new_v4().to_string();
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
mod e2e_tests;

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
        let mut bundle = load(&files, &sound).unwrap().bundle();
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

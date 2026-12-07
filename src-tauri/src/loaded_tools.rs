use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use tokio::sync::watch;
use tool::Tool;

use crate::{
    filesystem::FileSystem,
    tools::{ToolsError, load},
};

/// Installed tools as parsed from disk, so reading and writing their data
/// doesn't reload every file each time.
pub struct LoadedTools {
    files: FileSystem,
    by_id: Mutex<HashMap<String, Arc<Tool>>>,
    /// Counts tools whose files changed, so what shows them can look again.
    changes: watch::Sender<u64>,
}

impl LoadedTools {
    pub fn new(files: FileSystem) -> Self {
        LoadedTools {
            files,
            by_id: Mutex::new(HashMap::new()),
            changes: watch::Sender::default(),
        }
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<Tool>, ToolsError> {
        if let Some(tool) = self.by_id().get(tool_id) {
            return Ok(tool.clone());
        }
        // Compiling a tool plays its scenarios: off the async threads, and
        // without holding up every other tool meanwhile.
        let files = self.files.clone();
        let id = tool_id.to_string();
        let tool = tokio::task::spawn_blocking(move || load(&files, &id))
            .await
            .map_err(|error| ToolsError::Io(std::io::Error::other(error)))??;
        let tool = Arc::new(tool);
        self.by_id().insert(tool_id.to_string(), tool.clone());
        Ok(tool)
    }

    /// For when the tool's files change on disk.
    pub fn forget(&self, tool_id: &str) {
        self.by_id().remove(tool_id);
        self.changes.send_modify(|count| *count += 1);
    }

    fn by_id(&self) -> std::sync::MutexGuard<'_, HashMap<String, Arc<Tool>>> {
        self.by_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }
}

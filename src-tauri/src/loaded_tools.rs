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

    pub fn get(&self, tool_id: &str) -> Result<Arc<Tool>, ToolsError> {
        let mut by_id = self
            .by_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(tool) = by_id.get(tool_id) {
            return Ok(tool.clone());
        }
        let tool = Arc::new(load(&self.files, tool_id)?);
        by_id.insert(tool_id.to_string(), tool.clone());
        Ok(tool)
    }

    /// For when the tool's files change on disk.
    pub fn forget(&self, tool_id: &str) {
        let mut by_id = self
            .by_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        by_id.remove(tool_id);
        drop(by_id);
        self.changes.send_modify(|count| *count += 1);
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }
}

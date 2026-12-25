use std::{collections::HashMap, sync::Mutex};

use tool::Tool;
use tools_runtime::PublishedTool;

/// What the person is asked about.
pub enum PendingInstall {
    /// Made of files that were nobody's: agreeing creates it, as this
    /// device's.
    NewTool(Tool),
    /// Someone's.
    Published(PublishedTool),
}

impl PendingInstall {
    pub fn tool(&self) -> &Tool {
        match self {
            PendingInstall::NewTool(tool) => tool,
            PendingInstall::Published(published) => published.tool(),
        }
    }
}

/// Tools from links and files, checked, waiting for the person to agree to
/// install them, or not.
#[derive(Default)]
pub struct PendingInstalls(Mutex<HashMap<String, PendingInstall>>);

impl PendingInstalls {
    pub fn keep(&self, pending: PendingInstall) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        self.0
            .lock()
            .expect("never poisoned")
            .insert(id.clone(), pending);
        id
    }

    pub fn take(&self, pending_id: &str) -> Option<PendingInstall> {
        self.0.lock().expect("never poisoned").remove(pending_id)
    }
}

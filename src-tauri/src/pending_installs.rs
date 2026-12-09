use std::{collections::HashMap, sync::Mutex};

use tool::{Tool, ToolBundle};

use crate::tools::{PendingInstall, ToolsError, off_the_runtime};

/// What a shared bundle may unpack to, so a stranger's link can't fill the
/// device.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;

/// The tool a shared zip holds; refused if its rules don't compile or its
/// scenarios don't hold.
pub async fn compile(zip: Vec<u8>) -> Result<Tool, ToolsError> {
    off_the_runtime(move || Ok(ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?.compile()?)).await
}

/// Shared tools waiting for the person to agree to install them, or not.
#[derive(Default)]
pub struct PendingInstalls(Mutex<HashMap<String, PendingInstall>>);

impl PendingInstalls {
    pub fn keep(&self, tool: PendingInstall) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        self.0
            .lock()
            .expect("never poisoned")
            .insert(id.clone(), tool);
        id
    }

    pub fn take(&self, pending_id: &str) -> Option<PendingInstall> {
        self.0.lock().expect("never poisoned").remove(pending_id)
    }
}

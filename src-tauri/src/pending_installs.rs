use std::{collections::HashMap, sync::Mutex};

use crate::tools::PendingInstall;

/// Tools from links and files, checked, waiting for the person to agree to
/// install them, or not.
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

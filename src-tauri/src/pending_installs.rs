use std::{collections::HashMap, sync::Mutex};

use tools_runtime::CheckedTool;

/// Tools from links and files, checked, waiting for the person to agree to
/// install them, or not.
#[derive(Default)]
pub struct PendingInstalls(Mutex<HashMap<String, CheckedTool>>);

impl PendingInstalls {
    pub fn add(&self, checked: CheckedTool) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        self.0
            .lock()
            .expect("never poisoned")
            .insert(id.clone(), checked);
        id
    }

    pub fn take(&self, pending_id: &str) -> Option<CheckedTool> {
        self.0.lock().expect("never poisoned").remove(pending_id)
    }
}

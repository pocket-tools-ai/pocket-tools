//! The interface also hears `Changed` events for what no command changed, such as what arrives
//! from other devices.

use serde::Serialize;
use tauri::AppHandle;
use tauri_specta::Event;
use tool::ToolId;
use tools_runtime::ToolsChange;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, specta::Type, tauri_specta::Event)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Changed {
    /// Also when one's name or icon changes.
    InstalledTools,
    Tool {
        tool_id: ToolId,
    },
    ToolChangeRequests {
        tool_id: ToolId,
    },
    Draft {
        editor_id: String,
    },
}

impl From<ToolsChange> for Changed {
    fn from(change: ToolsChange) -> Self {
        match change {
            ToolsChange::InstalledTools => Changed::InstalledTools,
            ToolsChange::Tool { tool_id } => Changed::Tool { tool_id },
            ToolsChange::ToolChangeRequests { tool_id } => Changed::ToolChangeRequests { tool_id },
        }
    }
}

#[derive(Serialize, specta::Type)]
pub struct WithWhatChanged<T> {
    pub value: T,
    pub changed: Vec<Changed>,
}

pub fn emit_changes(app: &AppHandle, changed: impl IntoIterator<Item = Changed>) {
    for change in changed {
        if let Err(error) = change.clone().emit(app) {
            log::warn!("{change:?} could not be told: {error}");
        }
    }
}

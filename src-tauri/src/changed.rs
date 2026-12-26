//! What the interface reads again when something it shows changes: each
//! command that changes anything answers with what it changed, and the
//! interface hears of every change as a `Changed` event, also of those no
//! command made, as what arrives from other devices.

use serde::Serialize;
use tauri::AppHandle;
use tauri_specta::Event;
use tool::NetworkId;
use tools_runtime::ToolsChange;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, specta::Type, tauri_specta::Event)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Changed {
    /// Which tools there are, or what one is called or looks like.
    InstalledTools,
    Tool {
        tool_id: NetworkId,
    },
    ToolVersions {
        tool_id: NetworkId,
    },
    ToolChangeRequests {
        tool_id: NetworkId,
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
            ToolsChange::ToolVersions { tool_id } => Changed::ToolVersions { tool_id },
            ToolsChange::ToolChangeRequests { tool_id } => Changed::ToolChangeRequests { tool_id },
        }
    }
}

#[derive(Serialize, specta::Type)]
pub struct WithWhatChanged<T> {
    pub value: T,
    pub changed: Vec<Changed>,
}

pub fn tell(app: &AppHandle, changed: impl IntoIterator<Item = Changed>) {
    for change in changed {
        if let Err(error) = change.clone().emit(app) {
            log::warn!("{change:?} could not be told: {error}");
        }
    }
}

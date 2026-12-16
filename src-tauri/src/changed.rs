//! What the interface reads again when something it shows changes: each
//! command that changes anything answers with what it changed, and the
//! interface hears of every change as a `Changed` event, also of those no
//! command made, as what arrives from other devices.

use serde::Serialize;
use tauri::AppHandle;
use tauri_specta::Event;
use tool::NetworkId;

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
    Credits,
    Draft {
        editor_id: String,
    },
}

#[derive(Serialize, specta::Type)]
pub struct Mutated<T> {
    pub value: T,
    pub changed: Vec<Changed>,
}

pub fn tell(app: &AppHandle, changed: &[Changed]) {
    for change in changed {
        if let Err(error) = change.clone().emit(app) {
            log::warn!("{change:?} could not be told: {error}");
        }
    }
}

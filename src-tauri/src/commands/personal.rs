use futures::{Stream, StreamExt};
use tauri::State;
use tauri_plugin_subscriptions::subscription;

use super::CommandError;

use crate::tools::{InstalledTool, Tools};

/// The installed tools as the launcher lists them, now and after each change.
#[subscription]
pub async fn subscribe_to_tools(
    tools: State<'_, Tools>,
) -> Result<impl Stream<Item = Result<Vec<InstalledTool>, String>> + use<>, CommandError> {
    Ok(tools.watch_installed().map(Ok))
}

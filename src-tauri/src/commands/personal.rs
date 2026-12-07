use std::sync::Arc;

use futures::Stream;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_subscriptions::subscription;

use super::CommandError;

use crate::{
    app_node::AppNode,
    tools::{InstalledTool, Tools},
};

/// The installed tools, now and after each change, including a tool renamed
/// by changing its files.
#[subscription]
pub async fn subscribe_to_tools(
    app: AppHandle,
    node: State<'_, Arc<AppNode>>,
    tools: State<'_, Tools>,
) -> Result<impl Stream<Item = Result<Vec<InstalledTool>, String>> + use<>, CommandError> {
    let mut personal = node.personal();
    let mut tools_changed = tools.changes();
    Ok(async_stream::stream! {
        loop {
            personal.mark_unchanged();
            let tools = app.state::<Tools>().installed().await;
            yield Ok(tools);
            tokio::select! {
                changed = personal.changed() => if changed.is_err() { break },
                changed = tools_changed.changed() => if changed.is_err() { break },
            }
        }
    })
}

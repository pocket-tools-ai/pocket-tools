use std::sync::Arc;

use futures::Stream;
use tauri::State;
use tauri_plugin_subscriptions::subscription;
use tool::NetworkId;

use super::CommandError;

use crate::app_node::AppNode;

/// The ids of the installed tools, now and after each change.
#[subscription]
pub async fn subscribe_to_tools(
    node: State<'_, Arc<AppNode>>,
) -> Result<impl Stream<Item = Result<Vec<NetworkId>, String>> + use<>, CommandError> {
    let mut personal = node.personal();
    Ok(async_stream::stream! {
        loop {
            let ids = personal
                .borrow_and_update()
                .tools
                .iter()
                .map(|installed| installed.network_id)
                .collect();
            yield Ok(ids);
            if personal.changed().await.is_err() {
                break;
            }
        }
    })
}

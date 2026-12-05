use std::{collections::HashMap, sync::Arc};

use node::{Node, ToolNetwork};
use tokio::sync::Mutex;

use crate::{filesystem::FileSystem, tools::LoadedTools};

/// Set by `just dev` to the local mailbox server, until there is a deployed one.
fn mailbox_url() -> Option<String> {
    std::env::var("MAILBOX_URL")
        .ok()
        .or_else(|| option_env!("MAILBOX_URL").map(str::to_string))
}

/// The networks of the tools that are open right now. A tool's network runs
/// only while it is open; closed tools catch up through mailboxes when opened.
#[derive(Default)]
pub struct OpenNetworks(Mutex<HashMap<String, Arc<ToolNetwork>>>);

impl OpenNetworks {
    pub async fn open(
        &self,
        files: &FileSystem,
        node: &Node,
        loaded: &LoadedTools,
        tool_id: &str,
    ) -> Result<Arc<ToolNetwork>, String> {
        let mut open = self.0.lock().await;
        if let Some(network) = open.get(tool_id) {
            return Ok(network.clone());
        }
        let tool = loaded.get(tool_id).map_err(|error| error.to_string())?;
        let data = node.tool(tool);
        let dir = files
            .network_dir(data.network_id())
            .map_err(|error| error.to_string())?;
        let credentials = files.credentials().map_err(|error| error.to_string())?;
        let key = files.node_key().map_err(|error| error.to_string())?;
        let network = Arc::new(
            ToolNetwork::open(data, credentials, &dir, &key)
                .await
                .map_err(|error| error.to_string())?,
        );
        if let Some(url) = mailbox_url()
            && let Err(error) = network.connect_mailbox(&url).await
        {
            // Peers nearby still sync; the mailbox can be retried next time.
            eprintln!("{error}");
        }
        open.insert(tool_id.to_string(), network.clone());
        Ok(network)
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<ToolNetwork>, String> {
        self.0
            .lock()
            .await
            .get(tool_id)
            .cloned()
            .ok_or_else(|| format!("tool {tool_id} is not open"))
    }

    pub async fn close(&self, tool_id: &str) {
        let Some(network) = self.0.lock().await.remove(tool_id) else {
            return;
        };
        // Someone may still be holding it; it closes once they let go.
        if let Ok(network) = Arc::try_unwrap(network) {
            network.close().await;
        }
    }
}

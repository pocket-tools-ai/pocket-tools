use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use std::{collections::HashMap, sync::Arc, time::Duration};

use tokio::{sync::Mutex, task::JoinHandle};
use tool_node::ToolNode;

use crate::{filesystem::FileSystem, mailbox_url, tools::LoadedTools};

/// How long a left tool's node may keep running to hand what this device
/// published to its mailboxes.
const DELIVERY_LIMIT: Duration = Duration::from_secs(30);

/// The nodes of the tools that are open right now. A tool's node runs only
/// while it is open (and briefly after, to deliver); closed tools catch up
/// through mailboxes when opened.
#[derive(Default)]
pub struct OpenTools {
    open: Mutex<HashMap<String, Arc<ToolNode>>>,
    leaving: Mutex<HashMap<String, JoinHandle<()>>>,
}

impl OpenTools {
    pub async fn open(
        &self,
        files: &FileSystem,
        loaded: &LoadedTools,
        schema_validator: &Arc<JsonSchemaValidator>,
        sandbox: &Arc<QuickJsSandbox>,
        tool_id: &str,
    ) -> Result<Arc<ToolNode>, String> {
        let mut open = self.open.lock().await;
        if let Some(network) = open.get(tool_id) {
            return Ok(network.clone());
        }
        // Its databases are still in use until the node that is leaving closes.
        if let Some(leaving) = self.leaving.lock().await.remove(tool_id) {
            let _ = leaving.await;
        }
        let tool = loaded.get(tool_id).map_err(|error| error.to_string())?;
        let dir = files
            .network_dir(&tool.network_id().to_hex())
            .map_err(|error| error.to_string())?;
        let credentials = files.credentials().map_err(|error| error.to_string())?;
        let key = files.database_key().map_err(|error| error.to_string())?;
        let network = Arc::new(
            ToolNode::open(
                tool,
                schema_validator.clone(),
                sandbox.clone(),
                credentials,
                &dir,
                &key,
            )
            .await
            .map_err(|error| error.to_string())?,
        );
        if let Some(url) = mailbox_url() {
            network.connect_mailbox(&url).await;
        }
        open.insert(tool_id.to_string(), network.clone());
        Ok(network)
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<ToolNode>, String> {
        self.open
            .lock()
            .await
            .get(tool_id)
            .cloned()
            .ok_or_else(|| format!("tool {tool_id} is not open"))
    }

    /// The person left the tool: its node delivers what is left in the
    /// background, then closes.
    pub async fn leave(&self, tool_id: &str) {
        let Some(network) = self.open.lock().await.remove(tool_id) else {
            return;
        };
        let leaving = tokio::spawn(async move {
            network.close_once_delivered(DELIVERY_LIMIT).await;
        });
        self.leaving
            .lock()
            .await
            .insert(tool_id.to_string(), leaving);
    }

    /// Closes the tool's node now, for a tool that is going away.
    pub async fn close(&self, tool_id: &str) {
        if let Some(leaving) = self.leaving.lock().await.remove(tool_id) {
            leaving.abort();
        }
        let network = self.open.lock().await.remove(tool_id);
        if let Some(network) = network {
            network.close().await;
        }
    }
}

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use std::{collections::HashMap, sync::Arc};

use node::ToolNode;
use tokio::sync::Mutex;

use crate::{filesystem::FileSystem, tools::LoadedTools};

/// Set by `just dev` to the local mailbox server, until there is a deployed one.
fn mailbox_url() -> Option<String> {
    std::env::var("MAILBOX_URL")
        .ok()
        .or_else(|| option_env!("MAILBOX_URL").map(str::to_string))
}

/// The nodes of the tools that are open right now. A tool's node runs only
/// while it is open; closed tools catch up through mailboxes when opened.
#[derive(Default)]
pub struct OpenTools(Mutex<HashMap<String, Arc<ToolNode>>>);

impl OpenTools {
    pub async fn open(
        &self,
        files: &FileSystem,
        loaded: &LoadedTools,
        schema_validator: &Arc<JsonSchemaValidator>,
        sandbox: &Arc<QuickJsSandbox>,
        tool_id: &str,
    ) -> Result<Arc<ToolNode>, String> {
        let mut open = self.0.lock().await;
        if let Some(network) = open.get(tool_id) {
            return Ok(network.clone());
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
        if let Some(url) = mailbox_url()
            && let Err(error) = network.connect_mailbox(&url).await
        {
            // Peers nearby still sync; the mailbox can be retried next time.
            eprintln!("{error}");
        }
        open.insert(tool_id.to_string(), network.clone());
        Ok(network)
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<ToolNode>, String> {
        self.0
            .lock()
            .await
            .get(tool_id)
            .cloned()
            .ok_or_else(|| format!("tool {tool_id} is not open"))
    }

    pub async fn close(&self, tool_id: &str) {
        let network = self.0.lock().await.remove(tool_id);
        if let Some(network) = network {
            network.close().await;
        }
    }
}

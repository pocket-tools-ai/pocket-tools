use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tokio::{sync::Mutex, task::JoinHandle};
use tool_node::ToolNode;

use crate::{filesystem::FileSystem, mailbox_url, tools::LoadedTools};

/// How long a left tool's node may keep running to hand what this device
/// published to its mailboxes.
const DELIVERY_LIMIT: Duration = Duration::from_secs(30);

/// A network's node and the open tools that use it: tools with the same rules
/// share their data, so they share the node too.
struct OpenNetwork {
    node: Arc<ToolNode>,
    tools: HashSet<String>,
}

#[derive(Default)]
struct State {
    networks: HashMap<String, OpenNetwork>,
    network_of_tool: HashMap<String, String>,
    /// Nodes handing what they published to mailboxes before closing.
    leaving: HashMap<String, JoinHandle<()>>,
}

/// The nodes of the networks whose tools are open right now. A node runs
/// while one of its tools is open (and briefly after, to deliver); closed
/// tools catch up through mailboxes when opened.
#[derive(Default)]
pub struct OpenTools(Mutex<State>);

impl OpenTools {
    pub async fn open(
        &self,
        files: &FileSystem,
        loaded: &LoadedTools,
        schema_validator: &Arc<JsonSchemaValidator>,
        sandbox: &Arc<QuickJsSandbox>,
        tool_id: &str,
    ) -> Result<Arc<ToolNode>, String> {
        let tool = loaded.get(tool_id).map_err(|error| error.to_string())?;
        let network = tool.network_id().to_hex().to_string();
        let mut state = self.0.lock().await;
        state
            .network_of_tool
            .insert(tool_id.to_string(), network.clone());
        if let Some(open) = state.networks.get_mut(&network) {
            open.tools.insert(tool_id.to_string());
            return Ok(open.node.clone());
        }
        // Its databases are still in use until the node that is leaving closes.
        if let Some(leaving) = state.leaving.remove(&network) {
            let _ = leaving.await;
        }
        let dir = files
            .network_dir(&network)
            .map_err(|error| error.to_string())?;
        let credentials = files.credentials().map_err(|error| error.to_string())?;
        let node = Arc::new(
            ToolNode::open(
                tool,
                schema_validator.clone(),
                sandbox.clone(),
                credentials,
                &dir,
            )
            .await
            .map_err(|error| error.to_string())?,
        );
        if let Some(url) = mailbox_url() {
            node.connect_mailbox(&url).await;
        }
        state.networks.insert(
            network,
            OpenNetwork {
                node: node.clone(),
                tools: HashSet::from([tool_id.to_string()]),
            },
        );
        Ok(node)
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<ToolNode>, String> {
        let state = self.0.lock().await;
        state
            .network_of_tool
            .get(tool_id)
            .and_then(|network| state.networks.get(network))
            .map(|open| open.node.clone())
            .ok_or_else(|| format!("tool {tool_id} is not open"))
    }

    /// The person left the tool. If no other open tool uses its node, the
    /// node delivers what is left in the background, then closes.
    pub async fn leave(&self, tool_id: &str) {
        let mut state = self.0.lock().await;
        let Some(node) = Self::release(&mut state, tool_id) else {
            return;
        };
        let network = node.store().tool().network_id().to_hex().to_string();
        let leaving = tokio::spawn(async move {
            // Without a mailbox, there is nobody to deliver to.
            if mailbox_url().is_some() {
                node.close_once_delivered(DELIVERY_LIMIT).await;
            } else {
                node.close().await;
            }
        });
        state.leaving.insert(network, leaving);
    }

    /// For a tool that is going away: its node closes now if no other open
    /// tool uses it.
    pub async fn close(&self, tool_id: &str) {
        let node = {
            let mut state = self.0.lock().await;
            Self::release(&mut state, tool_id)
        };
        if let Some(node) = node {
            node.close().await;
        }
    }

    /// Takes the tool off its node, and hands back the node if it was the
    /// last tool using it.
    fn release(state: &mut State, tool_id: &str) -> Option<Arc<ToolNode>> {
        let network = state.network_of_tool.remove(tool_id)?;
        let open = state.networks.get_mut(&network)?;
        open.tools.remove(tool_id);
        if !open.tools.is_empty() {
            return None;
        }
        state.networks.remove(&network).map(|open| open.node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{ToolDraft, create_from_template};

    fn draft(name: &str) -> ToolDraft {
        ToolDraft {
            template: "app".to_string(),
            name: name.to_string(),
            purpose: String::new(),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn tools_with_the_same_rules_share_one_node() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let validator = Arc::new(JsonSchemaValidator::default());
        let sandbox = Arc::new(QuickJsSandbox::default());
        // Same template, different names: only the look differs.
        let compra = create_from_template(&files, &draft("Compra")).unwrap();
        let mercat = create_from_template(&files, &draft("Mercat")).unwrap();
        let open_tools = OpenTools::default();

        let first = open_tools
            .open(&files, &loaded, &validator, &sandbox, &compra.id)
            .await
            .unwrap();
        let second = open_tools
            .open(&files, &loaded, &validator, &sandbox, &mercat.id)
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&first, &second));

        open_tools.close(&compra.id).await;
        assert!(
            open_tools.get(&mercat.id).await.is_ok(),
            "Mercat still uses it"
        );
        assert!(open_tools.get(&compra.id).await.is_err());
        open_tools.close(&mercat.id).await;
        assert!(open_tools.get(&mercat.id).await.is_err());
    }
}

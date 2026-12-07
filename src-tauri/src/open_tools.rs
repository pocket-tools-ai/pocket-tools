use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tokio::{sync::Mutex, task::JoinHandle};
use tool_node::{EphemeralMessage, ToolNode};

use crate::{
    commands::CommandError, filesystem::FileSystem, loaded_tools::LoadedTools, mailbox_url,
};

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

/// Hands a short-lived message to an open tool: the id of the tool and the
/// message.
pub type DeliverEphemeral = Arc<dyn Fn(&str, &EphemeralMessage) + Send + Sync>;

/// The nodes of the networks whose tools are open right now. A node runs
/// while one of its tools is open (and briefly after, to deliver); closed
/// tools catch up through mailboxes when opened.
pub struct OpenTools {
    state: Arc<Mutex<State>>,
    /// What every node judges its tool's operations with.
    schema_validator: Arc<JsonSchemaValidator>,
    sandbox: Arc<QuickJsSandbox>,
    deliver_ephemeral: DeliverEphemeral,
}

impl OpenTools {
    pub fn new(
        schema_validator: Arc<JsonSchemaValidator>,
        sandbox: Arc<QuickJsSandbox>,
        deliver_ephemeral: DeliverEphemeral,
    ) -> Self {
        OpenTools {
            state: Arc::default(),
            schema_validator,
            sandbox,
            deliver_ephemeral,
        }
    }

    /// Each short-lived message the node accepts goes to every open tool on
    /// its network, until the node goes away.
    fn deliver_ephemeral_of(&self, node: &ToolNode, network: String) {
        let mut messages = node.ephemeral_messages();
        let state = self.state.clone();
        let deliver = self.deliver_ephemeral.clone();
        tokio::spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                let message = match messages.recv().await {
                    Ok(message) => message,
                    // Short-lived messages are only worth it while fresh.
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => return,
                };
                let tools: Vec<String> = match state.lock().await.networks.get(&network) {
                    Some(open) => open.tools.iter().cloned().collect(),
                    None => continue,
                };
                for tool_id in &tools {
                    deliver(tool_id, &message);
                }
            }
        });
    }

    pub async fn open(
        &self,
        files: &FileSystem,
        loaded: &LoadedTools,
        tool_id: &str,
    ) -> Result<Arc<ToolNode>, CommandError> {
        let tool = loaded.get(tool_id)?;
        let network = tool.network_id().to_hex().to_string();
        let mut state = self.state.lock().await;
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
        let dir = files.network_dir(&network)?;
        let credentials = files.credentials()?;
        let node = Arc::new(
            ToolNode::open(
                tool,
                self.schema_validator.clone(),
                self.sandbox.clone(),
                credentials,
                &dir,
            )
            .await?,
        );
        if let Some(url) = mailbox_url() {
            node.connect_mailbox(&url).await;
        }
        self.deliver_ephemeral_of(&node, network.clone());
        state.networks.insert(
            network,
            OpenNetwork {
                node: node.clone(),
                tools: HashSet::from([tool_id.to_string()]),
            },
        );
        Ok(node)
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<ToolNode>, CommandError> {
        let state = self.state.lock().await;
        state
            .network_of_tool
            .get(tool_id)
            .and_then(|network| state.networks.get(network))
            .map(|open| open.node.clone())
            .ok_or_else(|| format!("tool {tool_id} is not open").into())
    }

    /// The person left the tool. If no other open tool uses its node, the
    /// node delivers what is left in the background, then closes.
    pub async fn leave(&self, tool_id: &str) {
        let mut state = self.state.lock().await;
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
            let mut state = self.state.lock().await;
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
    use crate::tools::installed_for_tests;

    #[tokio::test(flavor = "multi_thread")]
    async fn tools_with_the_same_rules_share_one_node() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        // Same template, different names: only the look differs.
        let compra = installed_for_tests(&files, "Compra");
        let mercat = installed_for_tests(&files, "Mercat");
        let open_tools = OpenTools::new(
            Arc::new(JsonSchemaValidator::default()),
            Arc::new(QuickJsSandbox::default()),
            Arc::new(|_, _| {}),
        );

        let first = open_tools.open(&files, &loaded, &compra.id).await.unwrap();
        let second = open_tools.open(&files, &loaded, &mercat.id).await.unwrap();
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

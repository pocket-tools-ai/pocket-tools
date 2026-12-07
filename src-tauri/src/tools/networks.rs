//! The networks of the tools open right now. A network's node runs while one
//! of its tools is open (and briefly after, to deliver); closed tools catch
//! up through mailboxes when opened. Tools with the same rules share their
//! data, so they share the node too.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use tokio::task::JoinHandle;
use tool_node::{EphemeralMessage, ToolNode};

use super::{Tools, locked};
use crate::{commands::CommandError, mailbox_url};

/// How long a closed tool's node may keep running to hand what this device
/// published to its mailboxes.
const DELIVERY_LIMIT: Duration = Duration::from_secs(30);

/// Hands a short-lived message to an open tool: the id of the tool and the
/// message.
pub type DeliverEphemeral = Arc<dyn Fn(&str, &EphemeralMessage) + Send + Sync>;

struct OpenNetwork {
    node: Arc<ToolNode>,
    tools: HashSet<String>,
}

#[derive(Default)]
pub(super) struct Networks {
    open: HashMap<String, OpenNetwork>,
    /// Nodes handing what they published to mailboxes before closing.
    leaving: HashMap<String, JoinHandle<()>>,
}

impl Tools {
    /// Starts the network of the tool's data; it runs until the tool is
    /// closed.
    pub async fn open(&self, tool_id: &str) -> Result<Arc<ToolNode>, CommandError> {
        let tool = self.get(tool_id).await?;
        let network = tool.network_id().to_hex().to_string();
        let mut networks = self.networks.lock().await;
        if let Some(open) = networks.open.get_mut(&network) {
            open.tools.insert(tool_id.to_string());
            return Ok(open.node.clone());
        }
        // Its databases are still in use until the node that is leaving closes.
        if let Some(leaving) = networks.leaving.remove(&network) {
            let _ = leaving.await;
        }
        let dir = self.files.network_dir(&network)?;
        let credentials = self.files.credentials()?;
        let node = Arc::new(ToolNode::open(tool, credentials, &dir).await?);
        if let Some(url) = mailbox_url() {
            node.connect_mailbox(&url).await;
        }
        self.deliver_ephemeral_of(&node, network.clone());
        networks.open.insert(
            network,
            OpenNetwork {
                node: node.clone(),
                tools: HashSet::from([tool_id.to_string()]),
            },
        );
        Ok(node)
    }

    pub async fn node(&self, tool_id: &str) -> Result<Arc<ToolNode>, CommandError> {
        let networks = self.networks.lock().await;
        self.network_of(tool_id)
            .and_then(|network| networks.open.get(&network))
            .filter(|open| open.tools.contains(tool_id))
            .map(|open| open.node.clone())
            .ok_or_else(|| format!("tool {tool_id} is not open").into())
    }

    /// The person closed the tool. If no other open tool uses its node, the
    /// node delivers what is left in the background, then closes.
    pub async fn close(&self, tool_id: &str) {
        let mut networks = self.networks.lock().await;
        let Some((network, node)) = self.release(&mut networks, tool_id) else {
            return;
        };
        let leaving = tokio::spawn(async move {
            // Without a mailbox, there is nobody to deliver to.
            if mailbox_url().is_some() {
                node.close_once_delivered(DELIVERY_LIMIT).await;
            } else {
                node.close().await;
            }
        });
        networks.leaving.insert(network, leaving);
    }

    /// Once the network's node, if closing, has delivered and closed.
    pub(super) async fn closed(&self, network: &str) {
        let leaving = self.networks.lock().await.leaving.remove(network);
        if let Some(leaving) = leaving {
            let _ = leaving.await;
        }
    }

    /// Takes the tool off its node, and hands back the node if it was the
    /// last tool using it.
    fn release(&self, networks: &mut Networks, tool_id: &str) -> Option<(String, Arc<ToolNode>)> {
        let network = self.network_of(tool_id)?;
        let open = networks.open.get_mut(&network)?;
        open.tools.remove(tool_id);
        if !open.tools.is_empty() {
            return None;
        }
        let open = networks.open.remove(&network)?;
        Some((network, open.node))
    }

    /// Only of a tool compiled already, as every open one is.
    fn network_of(&self, tool_id: &str) -> Option<String> {
        locked(&self.compiled)
            .get(tool_id)
            .map(|tool| tool.network_id().to_hex().to_string())
    }

    /// Each short-lived message the node accepts goes to every open tool on
    /// its network, until the node goes away.
    fn deliver_ephemeral_of(&self, node: &ToolNode, network: String) {
        let mut messages = node.ephemeral_messages();
        let networks = self.networks.clone();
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
                let tools: Vec<String> = match networks.lock().await.open.get(&network) {
                    Some(open) => open.tools.iter().cloned().collect(),
                    None => continue,
                };
                for tool_id in &tools {
                    deliver(tool_id, &message);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        filesystem::FileSystem,
        tools::{installed_for_tests, tools_for_tests},
    };
    use std::sync::Arc;

    #[tokio::test(flavor = "multi_thread")]
    async fn tools_with_the_same_rules_share_one_node() {
        let (_folder, files) = FileSystem::temporary();
        let (_tools_folder, tools) = tools_for_tests(&files).await;
        // Same template, different names: only the look differs.
        let compra = installed_for_tests(&files, "Compra");
        let mercat = installed_for_tests(&files, "Mercat");
        let first = tools.open(&compra.id).await.unwrap();
        let second = tools.open(&mercat.id).await.unwrap();
        assert!(Arc::ptr_eq(&first, &second));

        tools.close(&compra.id).await;
        assert!(tools.node(&mercat.id).await.is_ok(), "Mercat still uses it");
        assert!(tools.node(&compra.id).await.is_err());
        tools.close(&mercat.id).await;
        assert!(tools.node(&mercat.id).await.is_err());
    }
}

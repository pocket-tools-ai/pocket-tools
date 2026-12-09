//! The networks of the tools open right now. A network's node runs while its
//! tool is open (and briefly after, to deliver); closed tools catch up
//! through mailboxes when opened.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use tokio::task::JoinHandle;
use tool::Tool;
use tool_node::{EphemeralMessage, ToolNode};

use super::Tools;
use crate::commands::CommandError;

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
    /// The network each open tool holds open, or the app itself while it
    /// works on one whose tool may be closed.
    holders: HashMap<String, String>,
    /// Nodes handing what they published to mailboxes before closing.
    leaving: HashMap<String, JoinHandle<()>>,
}

impl Tools {
    /// Starts the network of the tool's data; it runs until the tool is
    /// closed.
    pub async fn open(&self, tool_id: &str) -> Result<Arc<ToolNode>, CommandError> {
        // Not while the tool's files or record are changing: it would open
        // the version being replaced.
        let _changing = self.changing.lock().await;
        let tool = self.get(tool_id).await?;
        let node = self.open_as(tool_id, tool).await?;
        self.watch_updates(tool_id, &node).await;
        Ok(node)
    }

    /// Runs `work` on the node of `tool`'s network: the one that is open if
    /// the tool is, or one opened for the occasion, which then delivers what
    /// it published and closes.
    pub(super) async fn with_node<T>(
        &self,
        tool: Arc<Tool>,
        work: impl AsyncFnOnce(&ToolNode) -> T,
    ) -> Result<T, CommandError> {
        let holder = format!("app:{}", uuid::Uuid::new_v4().simple());
        let node = self.open_as(&holder, tool).await?;
        let done = work(&node).await;
        self.release(&holder).await;
        Ok(done)
    }

    /// Opens the network of `tool`'s data for `holder`, until it calls
    /// `release` with the same name: an open tool, or `with_node`.
    async fn open_as(&self, holder: &str, tool: Arc<Tool>) -> Result<Arc<ToolNode>, CommandError> {
        let network = tool.network_id().to_hex().to_string();
        let mut networks = self.networks.lock().await;
        if let Some(held) = networks.holders.get(holder)
            && held != &network
        {
            return Err(format!("{holder} holds another network open").into());
        }
        if let Some(open) = networks.open.get_mut(&network) {
            open.tools.insert(holder.to_string());
            let node = open.node.clone();
            networks.holders.insert(holder.to_string(), network);
            return Ok(node);
        }
        // Its databases are still in use until the node that is leaving closes.
        if let Some(leaving) = networks.leaving.remove(&network) {
            let _ = leaving.await;
        }
        let dir = self.files.network_dir(&network)?;
        let credentials = self.files.credentials()?;
        let node = Arc::new(ToolNode::open(tool, credentials, self.bundles.clone(), &dir).await?);
        if let Some(url) = &self.mailbox_url {
            node.connect_mailbox(url).await;
        }
        self.deliver_ephemeral_of(&node, network.clone());
        networks.holders.insert(holder.to_string(), network.clone());
        networks.open.insert(
            network,
            OpenNetwork {
                node: node.clone(),
                tools: HashSet::from([holder.to_string()]),
            },
        );
        Ok(node)
    }

    pub async fn node(&self, tool_id: &str) -> Result<Arc<ToolNode>, CommandError> {
        let networks = self.networks.lock().await;
        networks
            .holders
            .get(tool_id)
            .and_then(|network| networks.open.get(network))
            .filter(|open| open.tools.contains(tool_id))
            .map(|open| open.node.clone())
            .ok_or_else(|| format!("tool {tool_id} is not open").into())
    }

    /// The person closed the tool: its network is let go, and it moves to a
    /// newer version that arrived while it was open, if one did.
    pub async fn close(&self, tool_id: &str) {
        let _changing = self.changing.lock().await;
        self.release(tool_id).await;
        if let Err(error) = self.take_ready_update(tool_id).await {
            log::error!("Could not update {tool_id}: {error}");
        }
    }

    /// Lets go of the network `holder` held open. If nobody else holds it,
    /// its node delivers what is left in the background, then closes.
    pub(super) async fn release(&self, holder: &str) {
        let mut networks = self.networks.lock().await;
        let Some((network, node)) = self.detach(&mut networks, holder) else {
            return;
        };
        let has_mailbox = self.mailbox_url.is_some();
        let leaving = tokio::spawn(async move {
            // Without a mailbox, there is nobody to deliver to.
            if has_mailbox {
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
    fn detach(&self, networks: &mut Networks, tool_id: &str) -> Option<(String, Arc<ToolNode>)> {
        let network = networks.holders.remove(tool_id)?;
        let open = networks.open.get_mut(&network)?;
        open.tools.remove(tool_id);
        if !open.tools.is_empty() {
            return None;
        }
        let open = networks.open.remove(&network)?;
        Some((network, open.node))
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
    use std::sync::Arc;

    use crate::tools::test_device::{Device, mailbox, shopping_list};

    #[tokio::test(flavor = "multi_thread")]
    async fn the_app_works_on_a_tools_network_open_or_closed() {
        let (_mailbox, url) = mailbox().await;
        let device = Device::new(&url).await;
        // Same files, two tools: each is its own, with its own data.
        let compra = device.create(shopping_list("Compra")).await;
        let mercat = device.create(shopping_list("Compra")).await;
        let first = device.tools.open(&compra).await.unwrap();
        let second = device.tools.open(&mercat).await.unwrap();
        assert!(!Arc::ptr_eq(&first, &second));

        // While the tool is open, with the node that runs for it.
        let tool = device.tools.get(&compra).await.unwrap();
        let on_the_open_node = device
            .tools
            .with_node(tool.clone(), async |node| std::ptr::eq(node, &*first))
            .await
            .unwrap();
        assert!(on_the_open_node);
        assert!(device.tools.node(&compra).await.is_ok());

        // Once it is closed, with one opened for the occasion.
        device.tools.close(&compra).await;
        assert!(device.tools.node(&compra).await.is_err());
        let versions = device
            .tools
            .with_node(tool, async |node| node.store().versions().unwrap().len())
            .await
            .unwrap();
        assert_eq!(versions, 1);
        assert!(device.tools.node(&compra).await.is_err());
        device.tools.close(&mercat).await;
        device.close().await;
    }
}

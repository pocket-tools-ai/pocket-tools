//! The networks of the tools open right now. A network's node runs while its
//! tool is open (and briefly after, to deliver); closed tools catch up
//! through mailboxes when opened.

use std::{collections::HashMap, sync::Arc, time::Duration};

use tokio::task::JoinHandle;
use tool::Tool;
use tool_node::{EphemeralMessage, ToolNode, Update};

use super::{Tools, ToolsError};

/// How long a closed tool's node may keep running to hand what this device
/// published to its mailboxes.
const DELIVERY_LIMIT: Duration = Duration::from_secs(30);

/// Hands a short-lived message to an open tool: the id of the tool and the
/// message.
pub type DeliverEphemeral = Arc<dyn Fn(&str, &EphemeralMessage) + Send + Sync>;

struct OpenNetwork {
    node: Arc<ToolNode>,
    /// The tool the person has open on it, if they do. A network is one
    /// tool's.
    tool: Option<String>,
    /// How many pieces of the app's own work run on it right now.
    working: usize,
}

#[derive(Default)]
pub(super) struct Networks {
    open: HashMap<String, OpenNetwork>,
    /// Nodes handing what they published to mailboxes before closing.
    leaving: HashMap<String, JoinHandle<()>>,
}

impl Networks {
    /// The network the person has this tool open on.
    fn of(&self, tool_id: &str) -> Option<(&String, &OpenNetwork)> {
        self.open
            .iter()
            .find(|(_, open)| open.tool.as_deref() == Some(tool_id))
    }
}

impl Tools {
    /// Starts the network of the tool's data; it runs until the tool is
    /// closed. If the author's newest version that reached this device is
    /// not the one the tool runs, and it is sound, the tool moves to it
    /// first. One that arrives while the tool is open is taken the next time.
    pub async fn open(&self, tool_id: &str) -> Result<Arc<ToolNode>, ToolsError> {
        // Not while the tool's files or record are changing: it would open
        // the version being replaced.
        let _changing = self.changing.lock().await;
        let record = self.record(tool_id)?;
        let node = self.hold(&self.get(tool_id).await?, Some(tool_id)).await?;
        let newer = match node.update(record.bundle_hash).await? {
            Update::Ready { tool, .. } => tool,
            Update::Refused(reason) => {
                log::warn!("The newest version of {tool_id} is refused: {reason}");
                return Ok(node);
            }
            Update::UpToDate | Update::Later(_) => return Ok(node),
        };
        // Its network starts again, on the newer version.
        self.release(tool_id).await;
        let zip = newer.bundle().to_zip()?;
        self.blobs.put(&zip).await?;
        self.move_to(record, newer.clone(), tool::BundleHash::of(&zip))
            .await?;
        self.hold(&newer, Some(tool_id)).await
    }

    /// Runs `work` on the node of `tool`'s network: the one that is open if
    /// the tool is, or one opened for the occasion, which then delivers what
    /// it published and closes.
    pub(super) async fn with_node<T>(
        &self,
        tool: Arc<Tool>,
        work: impl AsyncFnOnce(&ToolNode) -> T,
    ) -> Result<T, ToolsError> {
        let node = self.hold(&tool, None).await?;
        let done = work(&node).await;
        let network = tool.network_id().to_string();
        let mut networks = self.networks.lock().await;
        if let Some(open) = networks.open.get_mut(&network) {
            open.working -= 1;
        }
        self.close_if_unused(&mut networks, &network);
        Ok(done)
    }

    /// The node of `tool`'s network, opened if it was not, and held open:
    /// by the tool with this id, until it is released, or by one more piece
    /// of the app's own work.
    async fn hold(
        &self,
        tool: &Arc<Tool>,
        opened_as: Option<&str>,
    ) -> Result<Arc<ToolNode>, ToolsError> {
        let network = tool.network_id().to_string();
        let mut networks = self.networks.lock().await;
        if !networks.open.contains_key(&network) {
            // Its databases are still in use until the node that is leaving
            // closes.
            if let Some(leaving) = networks.leaving.remove(&network) {
                let _ = leaving.await;
            }
            let dir = self.files.network_dir(&network)?;
            let credentials = self.files.credentials()?;
            let bundles = Arc::new(self.sharing.clone());
            let opening = ToolNode::open(tool.clone(), credentials, bundles, &dir);
            let node = Arc::new(opening.await?);
            if let Some(url) = &self.mailbox_url {
                node.connect_mailbox(url).await;
            }
            self.deliver_ephemeral_of(&node, network.clone());
            let open = OpenNetwork {
                node,
                tool: None,
                working: 0,
            };
            networks.open.insert(network.clone(), open);
        }
        let open = networks.open.get_mut(&network).expect("it is open now");
        match opened_as {
            Some(tool_id) => open.tool = Some(tool_id.to_string()),
            None => open.working += 1,
        }
        Ok(open.node.clone())
    }

    pub async fn node(&self, tool_id: &str) -> Result<Arc<ToolNode>, ToolsError> {
        let networks = self.networks.lock().await;
        let open = networks.of(tool_id).map(|(_, open)| open.node.clone());
        open.ok_or_else(|| ToolsError::NotOpen(tool_id.to_string()))
    }

    /// The person closed the tool: its network is let go.
    pub async fn close(&self, tool_id: &str) {
        let _changing = self.changing.lock().await;
        self.release(tool_id).await;
    }

    /// The tool is open no more: its network is let go.
    pub(super) async fn release(&self, tool_id: &str) {
        let mut networks = self.networks.lock().await;
        let Some(network) = networks.of(tool_id).map(|(network, _)| network.clone()) else {
            return;
        };
        if let Some(open) = networks.open.get_mut(&network) {
            open.tool = None;
        }
        self.close_if_unused(&mut networks, &network);
    }

    /// If neither the tool nor any work holds the network open, its node
    /// delivers what is left in the background, then closes.
    fn close_if_unused(&self, networks: &mut Networks, network: &str) {
        let unused = |open: &OpenNetwork| open.tool.is_none() && open.working == 0;
        if !networks.open.get(network).is_some_and(unused) {
            return;
        }
        let Some(open) = networks.open.remove(network) else {
            return;
        };
        let has_mailbox = self.mailbox_url.is_some();
        let leaving = tokio::spawn(async move {
            // Without a mailbox, there is nobody to deliver to.
            if has_mailbox {
                open.node.close_once_delivered(DELIVERY_LIMIT).await;
            } else {
                open.node.close().await;
            }
        });
        networks.leaving.insert(network.to_string(), leaving);
    }

    /// Once the network's node, if closing, has delivered and closed.
    pub(super) async fn closed(&self, network: &str) {
        let leaving = self.networks.lock().await.leaving.remove(network);
        if let Some(leaving) = leaving {
            let _ = leaving.await;
        }
    }

    /// Each short-lived message the node accepts goes to the tool that is
    /// open on its network, until the node goes away.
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
                let networks = networks.lock().await;
                let open_tool = networks
                    .open
                    .get(&network)
                    .and_then(|open| open.tool.clone());
                drop(networks);
                if let Some(tool_id) = open_tool {
                    deliver(&tool_id, &message);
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

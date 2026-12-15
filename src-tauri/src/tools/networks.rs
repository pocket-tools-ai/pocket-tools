//! The networks of the tools open right now. A network's node runs while its
//! tool is open (and briefly after, to deliver); closed tools catch up
//! through the relay when opened.

use std::{collections::HashMap, sync::Arc, time::Duration};

use tokio::task::JoinHandle;
use tool::{NetworkId, Tool};
use tool_node::{EphemeralMessage, NewOperations, ToolNode, TopicId, Update};

use super::{Tools, ToolsError, network_of};

/// How long a closed tool's node may keep running to hand what this device
/// published to the relay.
const DELIVERY_LIMIT: Duration = Duration::from_secs(30);

/// Hands a short-lived message to an open tool: the id of the tool and the
/// message.
pub type DeliverEphemeral = Arc<dyn Fn(&str, &EphemeralMessage) + Send + Sync>;

/// Tells an open tool that one of its logs has new operations: the id of the
/// tool, and which log.
pub type AnnounceNewOperations = Arc<dyn Fn(&str, &NewOperations) + Send + Sync>;

/// Tells an open tool that the members of one of its private topics changed:
/// the id of the tool, and the topic.
pub type AnnounceMembersChanged = Arc<dyn Fn(&str, &TopicId) + Send + Sync>;

struct OpenNetwork {
    node: Arc<ToolNode>,
    on_screen: bool,
    /// How many pieces of the app's own work run on it right now.
    working: usize,
    /// Hands what it hears about change requests to the live list.
    listening: JoinHandle<()>,
    announcing: JoinHandle<()>,
}

/// Who keeps a network running.
enum Holder {
    /// The person, who has the tool open, until they close it.
    Person,
    /// A piece of the app's own work, until it is done.
    Work,
}

/// Keyed by network, which is also the tool: a network is one tool's.
#[derive(Default)]
pub(super) struct Networks {
    open: HashMap<NetworkId, OpenNetwork>,
    /// Nodes handing what they published to the relay before closing.
    leaving: HashMap<NetworkId, JoinHandle<()>>,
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
        let node = self.hold(&self.get(tool_id).await?, Holder::Person).await?;
        let (newer, bundle) = match node.update(record.bundle_hash).await? {
            Update::Ready { tool, bundle } => (tool, bundle),
            Update::Refused(reason) => {
                log::warn!("The newest version of {tool_id} is refused: {reason}");
                return Ok(node);
            }
            Update::UpToDate | Update::Later(_) => return Ok(node),
        };
        // Its network starts again, on the newer version.
        self.release(tool_id).await;
        self.move_to(record, newer.clone(), bundle).await?;
        self.hold(&newer, Holder::Person).await
    }

    /// Runs `work` on the node of `tool`'s network: the one that is open if
    /// the tool is, or one opened for the occasion, which then delivers what
    /// it published and closes.
    pub(super) async fn with_node<T>(
        &self,
        tool: Arc<Tool>,
        work: impl AsyncFnOnce(&ToolNode) -> T,
    ) -> Result<T, ToolsError> {
        let node = self.hold(&tool, Holder::Work).await?;
        let done = work(&node).await;
        let network = tool.network_id();
        let mut networks = self.networks.lock().await;
        if let Some(open) = networks.open.get_mut(&network) {
            open.working -= 1;
        }
        self.close_if_unused(&mut networks, network);
        Ok(done)
    }

    /// The node of `tool`'s network, opened if it was not, and held open by
    /// `holder`.
    async fn hold(&self, tool: &Arc<Tool>, holder: Holder) -> Result<Arc<ToolNode>, ToolsError> {
        let network = tool.network_id();
        let mut networks = self.networks.lock().await;
        if !networks.open.contains_key(&network) {
            // Its databases are still in use until the node that is leaving
            // closes.
            if let Some(leaving) = networks.leaving.remove(&network) {
                let _ = leaving.await;
            }
            let dir = self.files.network_dir(&network.to_string())?;
            let credentials = self.files.credentials()?;
            let opening = ToolNode::open(
                tool.clone(),
                credentials,
                self.blobs.clone(),
                self.relays.clone(),
                self.iroh_relay.clone(),
                &dir,
            );
            let node = Arc::new(opening.await?);
            self.deliver_ephemeral_of(&node, network);
            self.announce_members_changed_of(&node, network);
            let open = OpenNetwork {
                listening: self.listen_for_change_requests(&node),
                announcing: self.announce_new_operations_of(&node, network),
                node,
                on_screen: false,
                working: 0,
            };
            networks.open.insert(network, open);
        }
        let open = networks.open.get_mut(&network).expect("it is open now");
        match holder {
            Holder::Person => open.on_screen = true,
            Holder::Work => open.working += 1,
        }
        Ok(open.node.clone())
    }

    /// The node of a tool the person has open.
    pub async fn node(&self, tool_id: &str) -> Result<Arc<ToolNode>, ToolsError> {
        let network = network_of(tool_id)?;
        let networks = self.networks.lock().await;
        let open = networks.open.get(&network).filter(|open| open.on_screen);
        let node = open.map(|open| open.node.clone());
        node.ok_or_else(|| ToolsError::NotOpen(tool_id.to_string()))
    }

    /// The person closed the tool: its network is let go.
    pub async fn close(&self, tool_id: &str) {
        let _changing = self.changing.lock().await;
        self.release(tool_id).await;
    }

    /// The tool is open no more: its network is let go.
    pub(super) async fn release(&self, tool_id: &str) {
        let Ok(network) = network_of(tool_id) else {
            return;
        };
        let mut networks = self.networks.lock().await;
        if let Some(open) = networks.open.get_mut(&network) {
            open.on_screen = false;
        }
        self.close_if_unused(&mut networks, network);
    }

    /// If neither the person nor any work holds the network open, its node
    /// delivers what is left in the background, then closes.
    fn close_if_unused(&self, networks: &mut Networks, network: NetworkId) {
        let unused = |open: &OpenNetwork| !open.on_screen && open.working == 0;
        if !networks.open.get(&network).is_some_and(unused) {
            return;
        }
        let Some(open) = networks.open.remove(&network) else {
            return;
        };
        let has_relay = self.relays.is_some();
        let leaving = tokio::spawn(async move {
            // Without a relay, there is nobody to deliver to.
            if has_relay {
                open.node.close_once_delivered(DELIVERY_LIMIT).await;
            } else {
                open.node.close().await;
            }
            // Only now: until it closes, it may still hear of change requests.
            open.listening.abort();
            open.announcing.abort();
        });
        networks.leaving.insert(network, leaving);
    }

    /// Once the network's node, if closing, has delivered and closed.
    pub(super) async fn closed(&self, network: NetworkId) {
        let leaving = self.networks.lock().await.leaving.remove(&network);
        if let Some(leaving) = leaving {
            let _ = leaving.await;
        }
    }

    /// Each log of the node's that gets new operations is told to its tool,
    /// until the task this gives is aborted, as its network closes.
    fn announce_new_operations_of(&self, node: &ToolNode, network: NetworkId) -> JoinHandle<()> {
        let mut new_operations = node.store().operations.new_operations();
        let store = node.store().clone();
        let announce = self.announce_new_operations.clone();
        let tool_id = network.to_string();
        tokio::spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                match new_operations.recv().await {
                    Ok(new) => announce(&tool_id, &new),
                    // Some were missed: every log is told with its length now.
                    Err(RecvError::Lagged(_)) => match every_log(&store) {
                        Ok(logs) => logs.iter().for_each(|log| announce(&tool_id, log)),
                        Err(error) => {
                            log::warn!("The logs of {tool_id} can't be read: {error}");
                            return;
                        }
                    },
                    Err(RecvError::Closed) => return,
                }
            }
        })
    }

    /// Each private topic of the node's whose members change is told to its
    /// tool, until the node goes away.
    fn announce_members_changed_of(&self, node: &ToolNode, network: NetworkId) {
        let mut changed = node.members_changed();
        let announce = self.announce_members_changed.clone();
        let tool_id = network.to_string();
        tokio::spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                match changed.recv().await {
                    Ok(topic) => announce(&tool_id, &topic),
                    // The tool reads the members again the next time.
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => return,
                }
            }
        });
    }

    /// Each short-lived message the node accepts goes to its tool, until the
    /// node goes away. Only a tool on screen listens for them.
    fn deliver_ephemeral_of(&self, node: &ToolNode, network: NetworkId) {
        let mut messages = node.ephemeral_messages();
        let deliver = self.deliver_ephemeral.clone();
        let tool_id = network.to_string();
        tokio::spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                match messages.recv().await {
                    Ok(message) => deliver(&tool_id, &message),
                    // Short-lived messages are only worth it while fresh.
                    Err(RecvError::Lagged(_)) => continue,
                    Err(RecvError::Closed) => return,
                }
            }
        });
    }
}

/// Every log of the tool's own topics, with its length now.
fn every_log(store: &tool_node::ToolStore) -> Result<Vec<NewOperations>, tool_node::StoreError> {
    let mut logs = Vec::new();
    for topic in store.operations.topics()? {
        for log in store.operations.all_logs_for_topic(&topic.id)? {
            logs.push(NewOperations {
                topic_id: topic.id.to_string(),
                log_id: log.log_id,
                author: log.author,
                length: log.length,
            });
        }
    }
    Ok(logs)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::tools::test_device::{Device, MemRelay, shopping_list};

    #[tokio::test(flavor = "multi_thread")]
    async fn the_app_works_on_a_tools_network_open_or_closed() {
        let relay = MemRelay::default();
        let device = Device::new(&relay).await;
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
            .with_node(tool, async |node| {
                node.store().versions.published().unwrap().len()
            })
            .await
            .unwrap();
        assert_eq!(versions, 1);
        assert!(device.tools.node(&compra).await.is_err());
        device.tools.close(&mercat).await;
        device.close().await;
    }
}

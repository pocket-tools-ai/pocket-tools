use tokio::sync::broadcast::{self, error::RecvError};
use tool::TopicId;
use tool_store::StoreEvent;

use crate::EphemeralMessage;

/// Whoever listens too slowly misses some: `ToolNode::events_to_catch_up` gives
/// what they can still use.
pub(crate) const NODE_EVENTS_BUFFER: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub enum NodeEvent {
    Store(StoreEvent),
    MembersChanged(TopicId),
    EphemeralReceived(EphemeralMessage),
}

pub struct NodeEvents {
    pub(crate) store_events: broadcast::Receiver<StoreEvent>,
    /// Never has a `NodeEvent::Store`: those come straight from the store.
    pub(crate) node_events: broadcast::Receiver<NodeEvent>,
}

impl NodeEvents {
    pub async fn recv(&mut self) -> Result<NodeEvent, RecvError> {
        tokio::select! {
            event = self.store_events.recv() => event.map(NodeEvent::Store),
            event = self.node_events.recv() => event,
        }
    }
}

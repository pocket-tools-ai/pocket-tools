//! Everything a tool's node says, as one stream: what its store says, and
//! what only the node knows.

use tokio::sync::broadcast::{self, error::RecvError};
use tool::TopicId;
use tool_store::StoreEvent;

use crate::EphemeralMessage;

/// Past these, whoever listens too slowly misses some of what only the node
/// knows: a short-lived message is only worth it while fresh, and who is in
/// a private topic is read again.
pub(crate) const NODE_EVENTS_BUFFER: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub enum NodeEvent {
    Store(StoreEvent),
    /// Of a private topic: who is in it now is read from the topic.
    MembersChanged(TopicId),
    /// From someone else, and let through by the tool's rules.
    EphemeralReceived(EphemeralMessage),
}

/// Everything a node says from the moment this was asked for.
pub struct NodeEvents {
    pub(crate) store_events: broadcast::Receiver<StoreEvent>,
    /// Never a `NodeEvent::Store`: those come straight from the store, so
    /// nothing stands between it and whoever listens.
    pub(crate) node_events: broadcast::Receiver<NodeEvent>,
}

impl NodeEvents {
    /// `Lagged` when this was asked too slowly to hear them all: whoever
    /// listens then reads again what it follows. `Closed` once the node is
    /// gone.
    pub async fn recv(&mut self) -> Result<NodeEvent, RecvError> {
        tokio::select! {
            event = self.store_events.recv() => event.map(NodeEvent::Store),
            event = self.node_events.recv() => event,
        }
    }
}

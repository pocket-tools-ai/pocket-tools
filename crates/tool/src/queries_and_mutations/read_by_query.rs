use serde::Serialize;

use crate::{
    TopicId,
    api::{HostCall, NodeCall, StoreCall},
};

/// What makes a query's output another once it changes.
#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ReadByQuery {
    /// Which topics this device is subscribed to.
    ListOfTopics,
    Topic {
        topic_id: TopicId,
    },
    Members {
        topic_id: TopicId,
    },
}

impl ReadByQuery {
    /// None for what never changes while the tool is open.
    pub(super) fn of_call(call: &NodeCall) -> Option<Self> {
        match call {
            NodeCall::Store(StoreCall::ListTopics {}) => Some(ReadByQuery::ListOfTopics),
            NodeCall::Store(
                StoreCall::AllLogsForTopic { topic_id }
                | StoreCall::GetLog { topic_id, .. }
                | StoreCall::GetLogByTimestamp { topic_id, .. },
            ) => Some(ReadByQuery::Topic {
                topic_id: *topic_id,
            }),
            NodeCall::Host(HostCall::GetMembers { topic_id }) => Some(ReadByQuery::Members {
                topic_id: *topic_id,
            }),
            NodeCall::Host(_) => None,
        }
    }
}

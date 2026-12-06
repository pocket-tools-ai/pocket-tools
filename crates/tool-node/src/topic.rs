use serde::{Deserialize, Serialize};
use tool::TopicId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Topic {
    pub id: TopicId,
    pub topic_type: String,
    /// What the tool named this topic within its type; empty for the one
    /// topic of that type the whole tool shares.
    pub key: String,
}

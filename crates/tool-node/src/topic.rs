use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Topic {
    #[serde(rename = "ref")]
    pub topic_ref: String,
    pub topic_type: String,
    /// What the tool named this topic within its type; empty for the one
    /// topic of that type the whole tool shares.
    pub key: String,
}

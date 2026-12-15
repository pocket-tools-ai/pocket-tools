//! The tool's own topics: the ones its rules name, which the tool reads and
//! writes through its calls.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tool::{BlobHash, TopicId};

use crate::{Envelope, ToolNode, ToolNodeError};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Topic {
    pub id: TopicId,
    pub topic_type: String,
    /// What the tool named this topic within its type; empty for the one
    /// topic of that type the whole tool shares.
    pub key: String,
}

impl ToolNode {
    /// Opens the topic of this type and key, the same one on every device.
    pub async fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, ToolNodeError> {
        let topic = self.store.topic(topic_type, key)?;
        self.topics.open(&topic).await?;
        Ok(topic)
    }

    /// Publishes an operation as this device's author, once the tool's rules
    /// accept it. Resolves with its hash after it has been taken in here.
    /// Refused until the author's version with the rules of the bundle this
    /// device runs has arrived. Every blob it names must be on this device;
    /// in a private topic, it names them encrypted to the topic's space.
    pub async fn publish(
        &self,
        topic_id: &TopicId,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<String, ToolNodeError> {
        for blob in &blobs {
            if !self.blobs().has(*blob).await {
                return Err(ToolNodeError::Blobs(format!(
                    "the blob {blob} is not on this device"
                )));
            }
        }
        let blobs = match self.topics.space(topic_id).await {
            Ok(Some(space)) => self.encrypted(&space, blobs).await?,
            _ => blobs,
        };
        let deps = self
            .store
            .prepare(topic_id, &self.author(), op_type, &payload, &blobs)?;
        let envelope = Envelope {
            deps,
            op_type: op_type.to_string(),
            payload,
            blobs,
            rules: self.store.tool().rules_hash().to_string(),
        };
        self.topics.publish(topic_id, envelope).await
    }
}

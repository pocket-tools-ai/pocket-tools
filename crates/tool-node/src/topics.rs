//! The tool's own topics in the open: the ones its rules name and do not
//! mark private, which the tool reads and writes through its calls.

use std::sync::Arc;

use p2panda::operation::Header;
use serde_json::Value;
use tool::{BlobHash, TopicId};

use crate::{
    Envelope, StoreError, ToolNode, ToolNodeError, Topic,
    envelope::signed_op,
    open_topic::{OnOperation, OpenTopic},
};

impl ToolNode {
    /// Opens the topic of this type and key, the same one on every device.
    pub async fn topic(&self, topic_type: &str, key: &str) -> Result<Topic, ToolNodeError> {
        let topic = self.store.operations.topic(topic_type, key)?;
        self.open_topic(&topic).await?;
        Ok(topic)
    }

    /// Starts syncing one of the tool's own topics, unless it is open
    /// already. A private one stays pending until someone in it adds this
    /// device.
    pub(crate) async fn open_topic(&self, topic: &Topic) -> Result<(), ToolNodeError> {
        if self.store.operations.is_private(&topic.topic_type)? {
            return self.wait_to_join(topic).await;
        }
        let opening = async {
            let (ephemeral, listening) = self.ephemeral.listen(&self.p2panda, topic, None).await?;
            let open = OpenTopic::open(
                &self.p2panda,
                topic.id,
                self.takes_in(topic.id),
                ephemeral,
                listening,
            )
            .await?;
            self.relay_topic(topic.id, open.importer());
            Ok(open)
        };
        self.topics.get_or_open(topic.id, opening).await?;
        Ok(())
    }

    /// What is done with each operation of one of the tool's own topics:
    /// the store takes it in and validates it, and the blobs it names are
    /// wanted.
    pub(crate) fn takes_in(&self, topic_id: TopicId) -> OnOperation<Envelope> {
        let (store, blob_sync) = (self.store.clone(), self.blob_sync.clone());
        Arc::new(move |header: &Header, envelope: &Envelope| {
            let (seq, op) = signed_op(header, envelope.clone());
            store.receive(&topic_id, seq, &op)?;
            blob_sync.received(topic_id, &op);
            Ok(())
        })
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
        let in_a_space = self.spaces.get(topic_id).await;
        let blobs = match &in_a_space {
            Some(open) => self.encrypted(&open.space, blobs).await?,
            None => blobs,
        };
        let deps =
            self.store
                .operations
                .prepare(topic_id, &self.author(), op_type, &payload, &blobs)?;
        let envelope = Envelope {
            deps,
            op_type: op_type.to_string(),
            payload,
            blobs: blobs.clone(),
            rules: self.store.tool().rules_hash().to_string(),
        };
        let header = match (in_a_space, self.topics.get(topic_id).await) {
            (Some(open), _) => open.publish(envelope).await?,
            (_, Some(open)) => open.publish(envelope).await?,
            _ => return Err(StoreError::UnknownTopic(topic_id.to_string()).into()),
        };
        let hash = header.hash().to_hex();
        self.blob_sync.keep_named(&hash, false, &blobs).await;
        self.nudge_relay();
        Ok(hash)
    }
}

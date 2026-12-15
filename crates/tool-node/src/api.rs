//! A tool's calls answered from its network.

use serde_json::Value;
use tool::{
    BlobHash, TopicId,
    api::{LoggedOp, Member, ToolBackend, TopicLog},
};

use crate::{SpaceTopic, StoreError, ToolNode, ToolNodeError, ToolTopic, Topic};

fn topic_id(topic: &str) -> Result<TopicId, ToolNodeError> {
    topic
        .parse()
        .map_err(|_| StoreError::UnknownTopic(topic.to_string()).into())
}

/// A tool names a topic by its id alone, private or not.
enum Named {
    Space(SpaceTopic),
    Topic(ToolTopic),
}

async fn named(node: &ToolNode, topic: &str) -> Result<Named, ToolNodeError> {
    let topic_id = topic_id(topic)?;
    if let Some(space) = node.spaces.get(&topic_id).await {
        return Ok(Named::Space(space));
    }
    node.open_topic(&topic_id).await.map(Named::Topic)
}

// On `&ToolNode`, since a node is shared by whoever works on it. A method of
// the node's named like one of these is called on `node`: on `self` it would
// be this one again.
impl ToolBackend for &ToolNode {
    type Error = ToolNodeError;
    type Topic = Topic;

    async fn me(&mut self) -> Result<String, ToolNodeError> {
        Ok(self.author().to_string())
    }

    async fn list_topics(&mut self) -> Result<Vec<Topic>, ToolNodeError> {
        let node: &ToolNode = self;
        Ok(node.list_topics()?)
    }

    async fn topic(&mut self, topic_type: &str, key: &str) -> Result<String, ToolNodeError> {
        let node: &ToolNode = self;
        Ok(node.topic(topic_type, key).await?.id().to_string())
    }

    // The logs are read from the store by the topic's id, whether this
    // device syncs it right now or not.
    async fn all_logs_for_topic(&mut self, topic: &str) -> Result<Vec<TopicLog>, ToolNodeError> {
        Ok(self
            .store
            .operations
            .all_logs_for_topic(&topic_id(topic)?)?)
    }

    async fn get_log(
        &mut self,
        topic: &str,
        log_id: &str,
        start: u64,
        end: u64,
    ) -> Result<Vec<LoggedOp>, ToolNodeError> {
        let Ok(log_id) = log_id.parse() else {
            return Ok(Vec::new());
        };
        Ok(self
            .store
            .operations
            .get_log(&topic_id(topic)?, &log_id, start, end)?)
    }

    async fn get_log_by_timestamp(
        &mut self,
        topic: &str,
        log_id: &str,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, ToolNodeError> {
        let Ok(log_id) = log_id.parse() else {
            return Ok(Vec::new());
        };
        Ok(self
            .store
            .operations
            .get_log_by_timestamp(&topic_id(topic)?, &log_id, start, end)?)
    }

    async fn store_blob(
        &mut self,
        bytes: Vec<u8>,
        mime: &str,
        topic: Option<&str>,
    ) -> Result<BlobHash, ToolNodeError> {
        let topic = topic.map(topic_id).transpose()?;
        self.blobs().store(bytes, mime, topic).await
    }

    async fn create_operation(
        &mut self,
        topic: &str,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<String, ToolNodeError> {
        let published = match named(self, topic).await? {
            Named::Space(space) => space.publish(op_type, payload, blobs).await,
            Named::Topic(open) => open.publish(op_type, payload, blobs).await,
        };
        Ok(published?.to_string())
    }

    async fn send_ephemeral(
        &mut self,
        topic: &str,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        match named(self, topic).await? {
            Named::Space(space) => space.send_ephemeral(message_type, payload).await,
            Named::Topic(open) => open.send_ephemeral(message_type, payload).await,
        }
    }

    async fn create_space(&mut self, topic_type: &str) -> Result<String, ToolNodeError> {
        let node: &ToolNode = self;
        Ok(node.create_space(topic_type).await?.id().to_string())
    }

    async fn join_space(&mut self, topic_type: &str, topic: &str) -> Result<String, ToolNodeError> {
        let node: &ToolNode = self;
        let joined = node.join_space(topic_type, topic_id(topic)?).await?;
        Ok(joined.id().to_string())
    }

    async fn get_members(&mut self, topic: &str) -> Result<Vec<Member>, ToolNodeError> {
        let space = self.open_space(&topic_id(topic)?).await?;
        Ok(space.members().borrow().clone())
    }

    async fn my_key_bundle(&mut self) -> Result<String, ToolNodeError> {
        self.key_bundle().await
    }

    async fn add_member(
        &mut self,
        topic: &str,
        key_bundle: &str,
        access: &str,
    ) -> Result<String, ToolNodeError> {
        let space = self.open_space(&topic_id(topic)?).await?;
        Ok(space.add_member(key_bundle, access).await?.to_string())
    }

    async fn remove_member(&mut self, topic: &str, member: &str) -> Result<(), ToolNodeError> {
        let space = self.open_space(&topic_id(topic)?).await?;
        let member = member
            .parse()
            .map_err(|_| ToolNodeError::Space(format!("{member} is nobody's key")))?;
        space.remove_member(&member).await
    }
}

//! A tool's calls answered from its network.

use serde_json::Value;
use tool::{
    BlobHash, TopicId,
    api::{LoggedOp, Member, ToolBackend, TopicLog},
};

use crate::{StoreError, ToolNode, ToolNodeError, Topic};

fn topic_id(topic: &str) -> Result<TopicId, ToolNodeError> {
    topic
        .parse()
        .map_err(|_| StoreError::UnknownTopic(topic.to_string()).into())
}

// On `&ToolNode`, since a node is shared by whoever works on it. A method of
// the node's named like one of these is called on `node`: on `self` it would
// be this one again.
impl ToolBackend for &ToolNode {
    type Error = ToolNodeError;
    type Topic = Topic;

    async fn me(&mut self) -> Result<String, ToolNodeError> {
        Ok(self.author())
    }

    async fn list_topics(&mut self) -> Result<Vec<Topic>, ToolNodeError> {
        Ok(self.store().operations.topics()?)
    }

    async fn topic(&mut self, topic_type: &str, key: &str) -> Result<String, ToolNodeError> {
        let node: &ToolNode = self;
        Ok(node.topic(topic_type, key).await?.id.to_string())
    }

    async fn all_logs_for_topic(&mut self, topic: &str) -> Result<Vec<TopicLog>, ToolNodeError> {
        Ok(self
            .store()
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
        Ok(self
            .store()
            .operations
            .get_log(&topic_id(topic)?, log_id, start, end)?)
    }

    async fn get_log_by_timestamp(
        &mut self,
        topic: &str,
        log_id: &str,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, ToolNodeError> {
        let store = self.store();
        Ok(store
            .operations
            .get_log_by_timestamp(&topic_id(topic)?, log_id, start, end)?)
    }

    async fn store_blob(&mut self, bytes: Vec<u8>, mime: &str) -> Result<BlobHash, ToolNodeError> {
        let node: &ToolNode = self;
        node.store_blob(bytes, mime).await
    }

    async fn create_operation(
        &mut self,
        topic: &str,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<String, ToolNodeError> {
        self.publish(&topic_id(topic)?, op_type, payload, blobs)
            .await
    }

    async fn send_ephemeral(
        &mut self,
        topic: &str,
        message_type: &str,
        payload: Value,
    ) -> Result<(), ToolNodeError> {
        let node: &ToolNode = self;
        node.send_ephemeral(&topic_id(topic)?, message_type, payload)
            .await
    }

    async fn create_space(&mut self, topic_type: &str) -> Result<String, ToolNodeError> {
        let node: &ToolNode = self;
        Ok(node.create_space(topic_type).await?.id.to_string())
    }

    async fn join_space(&mut self, topic_type: &str, topic: &str) -> Result<String, ToolNodeError> {
        let node: &ToolNode = self;
        let joined = node.join_space(topic_type, topic_id(topic)?).await?;
        Ok(joined.id.to_string())
    }

    async fn get_members(&mut self, topic: &str) -> Result<Vec<Member>, ToolNodeError> {
        let members = self.members(&topic_id(topic)?).await?;
        Ok(members.borrow().clone())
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
        let node: &ToolNode = self;
        node.add_member(&topic_id(topic)?, key_bundle, access).await
    }

    async fn remove_member(&mut self, topic: &str, member: &str) -> Result<(), ToolNodeError> {
        let node: &ToolNode = self;
        node.remove_member(&topic_id(topic)?, member).await
    }
}

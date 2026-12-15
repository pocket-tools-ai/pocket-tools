//! A tool's calls answered from its network, and from its store.

use serde_json::{Value, json};
use tool::TopicId;
use tool_store::{Call, Database, HostCall, StoreError};

use crate::{SpaceTopic, ToolNode, ToolNodeError, ToolTopic};

/// A tool names a topic by its id alone, private or not.
enum Named {
    Space(SpaceTopic),
    Topic(ToolTopic),
}

async fn named(node: &ToolNode, topic_id: &TopicId) -> Result<Named, ToolNodeError> {
    if let Some(space) = node.spaces.get(topic_id).await {
        return Ok(Named::Space(space));
    }
    node.open_topic(topic_id).await.map(Named::Topic)
}

impl ToolNode {
    /// Everything the tool's store holds on this device, copied to a
    /// database in memory: what a tool editor's stand-in starts from.
    pub fn store_copy(&self) -> Result<Database, StoreError> {
        self.store.copy_in_memory()
    }

    /// Answers a call the tool makes through the tool API.
    pub async fn answer(&self, call: Call) -> Result<Value, ToolNodeError> {
        let call = match call {
            Call::Store(call) => return Ok(self.store.answer(call)?),
            Call::Host(call) => call,
        };
        Ok(match call {
            HostCall::Me {} => json!(self.author()),
            HostCall::Topic { topic_type, key } => json!(self.topic(&topic_type, &key).await?.id()),
            HostCall::StoreBlob {
                bytes,
                mime,
                options,
            } => json!(self.blobs().store(bytes.0, &mime, options.topic).await?),
            HostCall::CreateOperation {
                topic_id,
                op_type,
                payload,
                options,
            } => json!(match named(self, &topic_id).await? {
                Named::Space(space) => space.publish(&op_type, payload, options.blobs).await?,
                Named::Topic(open) => open.publish(&op_type, payload, options.blobs).await?,
            }),
            HostCall::SendEphemeral {
                topic_id,
                message_type,
                payload,
            } => json!(match named(self, &topic_id).await? {
                Named::Space(space) => space.send_ephemeral(&message_type, payload).await?,
                Named::Topic(open) => open.send_ephemeral(&message_type, payload).await?,
            }),
            HostCall::CreateSpace { topic_type } => {
                json!(self.create_space(&topic_type).await?.id())
            }
            HostCall::JoinSpace {
                topic_type,
                topic_id,
            } => json!(self.join_space(&topic_type, topic_id).await?.id()),
            HostCall::GetMembers { topic_id } => {
                let space = self.open_space(&topic_id).await?;
                let members = space.members().borrow().clone();
                json!(members)
            }
            HostCall::MyKeyBundle {} => json!(self.key_bundle().await?),
            HostCall::AddMember {
                topic_id,
                key_bundle,
                access,
            } => {
                let space = self.open_space(&topic_id).await?;
                json!(space.add_member(&key_bundle, &access).await?)
            }
            HostCall::RemoveMember { topic_id, member } => {
                let space = self.open_space(&topic_id).await?;
                json!(space.remove_member(&member).await?)
            }
        })
    }
}

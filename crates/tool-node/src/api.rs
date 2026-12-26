//! A tool's calls answered from its network, and from its store.

use serde_json::{Value, json};
use tool::api::{Base64, HostCall, NodeCall};
use tool::{BlobHash, TopicId};
use tool_store::{Database, StoreError, StoredBlob};

use crate::{ShownBlob, SpaceTopic, ToolNode, ToolNodeError, ToolTopic};

/// What a topic id is of: a tool names a topic by its id alone, private or not.
pub(crate) enum TopicOrSpace {
    Space(SpaceTopic),
    Topic(ToolTopic),
}

pub(crate) fn topic_or_space(
    node: &ToolNode,
    topic_id: &TopicId,
) -> Result<TopicOrSpace, ToolNodeError> {
    if let Some(space) = node.spaces.get(topic_id) {
        return Ok(TopicOrSpace::Space(space));
    }
    node.get_synced_public_topic(topic_id)
        .map(TopicOrSpace::Topic)
}

impl ToolNode {
    /// Everything the tool's store holds on this device, copied to a
    /// database in memory: what a tool editor's simulated backend starts from.
    pub fn store_copy(&self) -> Result<Database, StoreError> {
        self.store.copy_in_memory()
    }

    /// Keeps bytes the tool stored, `mime` saying what they are; gives the
    /// hash an operation names them by. `topic` is the topic of that
    /// operation, which a private one needs: the bytes are encrypted to its
    /// space before they are kept, so the hash is the ciphertext's. They are
    /// kept until the node closes, and for good once an operation names
    /// them.
    pub async fn store_blob(
        &self,
        bytes: Vec<u8>,
        mime: &str,
        topic: Option<TopicId>,
    ) -> Result<BlobHash, ToolNodeError> {
        let space = match &topic {
            None => None,
            Some(topic) => match self.spaces.get(topic) {
                Some(space) => Some(space),
                // What is stored for an operation in a topic in the open
                // stays as it is.
                None if self.store.topics.topic_type(topic)?.is_some() => None,
                None => return Err(StoreError::UnknownTopic(topic.to_string()).into()),
            },
        };
        let bytes = match &space {
            Some(space) => space.encrypt_blob(&bytes).await?,
            None => bytes,
        };
        let stored = StoredBlob {
            mime: mime.to_string(),
            private_topic: space.map(|space| space.id()),
        };
        self.blobs().store(bytes, &stored).await
    }

    /// A blob the tool shows: one it stored, or one an operation names,
    /// once it is on this device. Decrypted, if it is of a private topic
    /// this device is in.
    pub async fn read_blob(&self, hash: &BlobHash) -> Result<Option<ShownBlob>, ToolNodeError> {
        let Some(kept) = self.blobs().read_stored_or_named(hash).await? else {
            return Ok(None);
        };
        let space = match kept.of_topic {
            Some(topic) => self.spaces.get(&topic),
            None => None,
        };
        let bytes = match space {
            Some(space) => space.decrypt_blob(&kept.bytes).await?,
            None => kept.bytes,
        };
        Ok(Some(ShownBlob {
            bytes,
            mime: kept.mime,
        }))
    }

    /// Answers a call the tool makes through the tool API.
    pub async fn answer(&self, call: NodeCall) -> Result<Value, ToolNodeError> {
        let call = match call {
            NodeCall::Store(call) => return Ok(self.store.answer_store_call(call)?),
            NodeCall::Host(call) => call,
        };
        Ok(match call {
            HostCall::Me {} => json!(self.author()),
            HostCall::Manifest {} => json!(self.tool().manifest()),
            HostCall::Topic { topic_type, key } => json!(
                self.subscribe_to_public_topic(&topic_type, &key)
                    .await?
                    .id()
            ),
            HostCall::StoreBlob {
                bytes,
                mime,
                options,
            } => json!(self.store_blob(bytes.0, &mime, options.topic).await?),
            HostCall::ReadBlob { hash } => {
                let blob = self.read_blob(&hash).await?;
                json!(Base64(blob.ok_or(ToolNodeError::BlobNotHere(hash))?.bytes))
            }
            HostCall::CreateOperation {
                topic_id,
                op_type,
                payload,
                options,
            } => json!(match topic_or_space(self, &topic_id)? {
                TopicOrSpace::Space(space) =>
                    space.publish(&op_type, payload, options.blobs).await?,
                TopicOrSpace::Topic(open) => open.publish(&op_type, payload, options.blobs).await?,
            }),
            HostCall::SendEphemeral {
                topic_id,
                message_type,
                payload,
            } => json!(match topic_or_space(self, &topic_id)? {
                TopicOrSpace::Space(space) => space.send_ephemeral(&message_type, payload).await?,
                TopicOrSpace::Topic(open) => open.send_ephemeral(&message_type, payload).await?,
            }),
            HostCall::CreateSpace { topic_type } => {
                json!(self.create_space(&topic_type).await?.id())
            }
            HostCall::JoinSpace {
                topic_type,
                topic_id,
            } => json!(self.join_space(&topic_type, topic_id).await?.id()),
            HostCall::GetMembers { topic_id } => {
                let space = self.get_synced_private_topic(&topic_id)?;
                let members = space.members().borrow().clone();
                json!(members)
            }
            HostCall::MyKeyBundle {} => json!(self.key_bundle().await?),
            HostCall::AddMember {
                topic_id,
                key_bundle,
                access,
            } => {
                let space = self.get_synced_private_topic(&topic_id)?;
                json!(space.add_member(&key_bundle, access).await?)
            }
            HostCall::RemoveMember { topic_id, member } => {
                let space = self.get_synced_private_topic(&topic_id)?;
                json!(space.remove_member(&member).await?)
            }
        })
    }
}

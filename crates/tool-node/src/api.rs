use serde_json::{Value, json};
use tool::api::{Base64, HostCall, NodeCall};
use tool::{BlobHash, TopicId};
use tool_store::{Database, StoreError, StoredBlob};

use crate::{ShownBlob, ToolNode, ToolNodeError};

impl ToolNode {
    pub fn store_copy(&self) -> Result<Database, StoreError> {
        self.store.copy_in_memory()
    }

    /// For a private topic the bytes are encrypted first, so the hash is the
    /// ciphertext's. Kept only until the node closes, unless an operation names
    /// them.
    pub async fn store_blob(
        &self,
        bytes: Vec<u8>,
        mime: &str,
        topic: Option<TopicId>,
    ) -> Result<BlobHash, ToolNodeError> {
        let private_topic = match &topic {
            None => None,
            Some(topic) => match self.topics.get(topic) {
                Some(open) => open.is_private().then_some(open),
                None if self.store.topics.topic_type(topic)?.is_some() => None,
                None => return Err(StoreError::UnknownTopic(topic.to_string()).into()),
            },
        };
        let bytes = match &private_topic {
            Some(topic) => topic.membership()?.encrypt_blob(&bytes).await?,
            None => bytes,
        };
        let stored = StoredBlob {
            mime: mime.to_string(),
            private_topic: private_topic.map(|topic| topic.id()),
        };
        self.blobs().store(bytes, &stored).await
    }

    pub async fn read_blob(&self, hash: &BlobHash) -> Result<Option<ShownBlob>, ToolNodeError> {
        let Some(kept) = self.blobs().read_stored_or_named(hash).await? else {
            return Ok(None);
        };
        let topic = kept.of_topic.and_then(|topic| self.topics.get(&topic));
        let bytes = match topic {
            Some(topic) if topic.is_private() => {
                topic.membership()?.decrypt_blob(&kept.bytes).await?
            }
            _ => kept.bytes,
        };
        Ok(Some(ShownBlob {
            bytes,
            mime: kept.mime,
        }))
    }

    pub async fn answer(&self, call: NodeCall) -> Result<Value, ToolNodeError> {
        let call = match call {
            NodeCall::Store(call) => return Ok(self.store.answer_store_call(call)?),
            NodeCall::Host(call) => call,
        };
        Ok(match call {
            HostCall::Me {} => json!(self.author()),
            HostCall::Author {} => json!(self.tool().genesis().author),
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
            } => {
                let topic = self.get_open_topic(&topic_id)?;
                json!(topic.publish(&op_type, payload, options.blobs).await?)
            }
            HostCall::SendEphemeral {
                topic_id,
                message_type,
                payload,
            } => {
                let topic = self.get_open_topic(&topic_id)?;
                json!(topic.send_ephemeral(&message_type, payload).await?)
            }
            HostCall::CreateSpace { topic_type } => {
                json!(self.create_private_topic(&topic_type).await?.id())
            }
            HostCall::JoinSpace {
                topic_type,
                topic_id,
            } => json!(self.join_private_topic(&topic_type, topic_id).await?.id()),
            HostCall::GetMembers { topic_id } => {
                let topic = self.get_open_topic(&topic_id)?;
                let members = topic.members()?.borrow().clone();
                json!(members)
            }
            HostCall::MyKeyBundle {} => json!(self.key_bundle().await?),
            HostCall::AddMember {
                topic_id,
                key_bundle,
                access,
            } => {
                let topic = self.get_open_topic(&topic_id)?;
                json!(topic.add_member(&key_bundle, access).await?)
            }
            HostCall::RemoveMember { topic_id, member } => {
                let topic = self.get_open_topic(&topic_id)?;
                json!(topic.remove_member(&member).await?)
            }
        })
    }
}

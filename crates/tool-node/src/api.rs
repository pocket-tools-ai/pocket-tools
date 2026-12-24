//! A tool's calls answered from its network, and from its store.

use serde_json::{Value, json};
use tool::{BlobHash, TopicId};
use tool_store::{Call, Database, HostCall, StoreError, StoredBlob};

use crate::{ShownBlob, SpaceTopic, ToolNode, ToolNodeError, ToolTopic};

/// A tool names a topic by its id alone, private or not.
enum Named {
    Space(SpaceTopic),
    Topic(ToolTopic),
}

fn named(node: &ToolNode, topic_id: &TopicId) -> Result<Named, ToolNodeError> {
    if let Some(space) = node.spaces.get(topic_id) {
        return Ok(Named::Space(space));
    }
    node.open_topic(topic_id).map(Named::Topic)
}

impl ToolNode {
    /// Everything the tool's store holds on this device, copied to a
    /// database in memory: what a tool editor's stand-in starts from.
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
        let Some(kept) = self.blobs().kept(hash).await? else {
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
    pub async fn answer(&self, call: Call) -> Result<Value, ToolNodeError> {
        let call = match call {
            Call::Store(call) => return Ok(self.store.answer(call)?),
            Call::Host(call) => call,
        };
        Ok(match call {
            HostCall::Me {} => json!(self.author()),
            HostCall::Manifest {} => json!(self.tool().manifest()),
            HostCall::Topic { topic_type, key } => json!(self.topic(&topic_type, &key).await?.id()),
            HostCall::StoreBlob {
                bytes,
                mime,
                options,
            } => json!(self.store_blob(bytes.0, &mime, options.topic).await?),
            HostCall::CreateOperation {
                topic_id,
                op_type,
                payload,
                options,
            } => json!(match named(self, &topic_id)? {
                Named::Space(space) => space.publish(&op_type, payload, options.blobs).await?,
                Named::Topic(open) => open.publish(&op_type, payload, options.blobs).await?,
            }),
            HostCall::SendEphemeral {
                topic_id,
                message_type,
                payload,
            } => json!(match named(self, &topic_id)? {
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
                let space = self.open_space(&topic_id)?;
                let members = space.members().borrow().clone();
                json!(members)
            }
            HostCall::MyKeyBundle {} => json!(self.key_bundle().await?),
            HostCall::AddMember {
                topic_id,
                key_bundle,
                access,
            } => {
                let space = self.open_space(&topic_id)?;
                json!(space.add_member(&key_bundle, access).await?)
            }
            // A node is one tool's: whoever has several bridges the calls.
            HostCall::CallOne { .. } => return Err(ToolNodeError::NoOtherToolAnswers),
            HostCall::CallAll { .. } => json!([]),
            HostCall::RemoveMember { topic_id, member } => {
                let space = self.open_space(&topic_id)?;
                json!(space.remove_member(&member).await?)
            }
        })
    }
}

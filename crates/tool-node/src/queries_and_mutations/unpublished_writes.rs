use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tool::{
    Author, BlobHash, OpHash, TopicId,
    api::{Access, Base64, HostCall, InputFile, Member, NodeCall},
};
use tool_store::{Database, MAX_BLOB_BYTES, StoreError, ToolStore, Topic};

use crate::{
    ToolNode, ToolNodeError,
    topics::{MemberToAdd, NewGroup, new_private_group_id},
};

/// What a mutation has written so far in one tool, in a copy of its data that
/// only that mutation sees.
pub struct UnpublishedWrites {
    me: Author,
    order: CreationOrder,
    written: Mutex<Written>,
}

struct Written {
    copy: ToolStore,
    /// Only of the groups whose members it changed, or that it started or
    /// joined.
    members: HashMap<TopicId, Vec<Member>>,
    /// Whether each group it started is private.
    started_groups: HashMap<TopicId, bool>,
    writes: Vec<Write>,
}

struct Write {
    /// Among those of every tool the mutation writes in.
    place: u64,
    what: WhatToWrite,
}

enum WhatToWrite {
    Subscription(Topic),
    NewGroup {
        /// The final one too, unless the group is public: then it is known once
        /// what creates it is signed.
        id: TopicId,
        topic_type: String,
        private: bool,
    },
    NewMember {
        topic_id: TopicId,
        new_member: String,
        access: Access,
    },
    RemovedMember {
        topic_id: TopicId,
        member: Author,
    },
    Blob {
        /// The final one too, unless it is of a private group: then it is known
        /// once the bytes are encrypted.
        hash: BlobHash,
        blob: InputFile,
        topic: Option<TopicId>,
    },
    Operation {
        /// Until it is signed.
        stand_in_hash: OpHash,
        topic_id: TopicId,
        op_type: String,
        payload: Value,
        blobs: Vec<BlobHash>,
    },
}

/// One for all the tools a mutation writes in: an operation of one may name
/// another's.
#[derive(Clone, Default)]
pub struct CreationOrder(Arc<AtomicU64>);

/// What to go back to if something the mutation calls fails.
pub struct Checkpoint {
    copy: Database,
    members: HashMap<TopicId, Vec<Member>>,
    writes_count: usize,
}

impl Written {
    fn topic(&self, id: &TopicId) -> Result<Topic, ToolNodeError> {
        let subscribed = self.copy.topics.subscribed()?;
        let topic = subscribed.into_iter().find(|topic| topic.id() == *id);
        topic.ok_or_else(|| StoreError::UnknownTopic(id.to_string()).into())
    }

    fn is_subscribed(&self, id: &TopicId) -> Result<bool, ToolNodeError> {
        Ok(self.copy.topics.topic_type(id)?.is_some())
    }

    /// With the topic it was stored for.
    fn unpublished_blob(&self, wanted: &BlobHash) -> Option<(&InputFile, Option<TopicId>)> {
        self.writes.iter().find_map(|write| match &write.what {
            WhatToWrite::Blob { hash, blob, topic } if hash == wanted => Some((blob, *topic)),
            _ => None,
        })
    }
}

impl UnpublishedWrites {
    pub fn on_a_copy_of(node: &ToolNode, order: CreationOrder) -> Result<Self, ToolNodeError> {
        let copy = ToolStore::new(node.store.tool().clone(), node.store_copy()?)?;
        Ok(UnpublishedWrites {
            me: node.author(),
            order,
            written: Mutex::new(Written {
                copy,
                members: HashMap::new(),
                started_groups: HashMap::new(),
                writes: Vec::new(),
            }),
        })
    }

    fn written(&self) -> MutexGuard<'_, Written> {
        self.written
            .lock()
            .expect("nothing panics while holding it")
    }

    pub fn checkpoint(&self) -> Result<Checkpoint, ToolNodeError> {
        let written = self.written();
        Ok(Checkpoint {
            copy: written.copy.copy_in_memory()?,
            members: written.members.clone(),
            writes_count: written.writes.len(),
        })
    }

    pub fn go_back_to(&self, checkpoint: Checkpoint) -> Result<(), ToolNodeError> {
        let mut written = self.written();
        written.copy = ToolStore::new(written.copy.tool().clone(), checkpoint.copy)?;
        written.members = checkpoint.members;
        written.writes.truncate(checkpoint.writes_count);
        Ok(())
    }

    fn write_later(&self, written: &mut Written, what: WhatToWrite) {
        let place = self.order.0.fetch_add(1, Ordering::Relaxed);
        written.writes.push(Write { place, what });
    }

    pub(super) async fn answer(
        &self,
        node: &ToolNode,
        call: NodeCall,
    ) -> Result<Value, ToolNodeError> {
        let call = match call {
            NodeCall::Store(call) => return Ok(self.written().copy.answer_store_call(call)?),
            NodeCall::Host(call) => call,
        };
        Ok(match call {
            HostCall::CreateOperation {
                topic_id,
                op_type,
                payload,
                options,
            } => {
                self.check_may_write(node, &topic_id)?;
                self.check_can_name(node, &topic_id, &options.blobs).await?;
                self.create_operation(topic_id, op_type, payload, options.blobs)?
            }
            HostCall::Topic { topic_type, key } => {
                let id = node.tool().topic_id(&topic_type, &key);
                let id = id.map_err(StoreError::from)?;
                self.subscribe(&id, |copy| {
                    copy.topics.subscribe_to_open_topic(&topic_type, &key)
                })?;
                json!(id)
            }
            HostCall::JoinGroup {
                topic_type,
                topic_id,
            } => {
                self.subscribe(&topic_id, |copy| {
                    copy.topics.subscribe_to_group(&topic_type, topic_id)
                })?;
                json!(topic_id)
            }
            HostCall::CreateGroup {
                topic_type,
                options,
            } => json!(self.create_group(topic_type, options.private)?),
            HostCall::GetMembers { topic_id } => json!(self.members(node, &topic_id)?),
            HostCall::AddMember {
                topic_id,
                member,
                access,
            } => json!(self.add_member(node, topic_id, member, access)?),
            HostCall::RemoveMember { topic_id, member } => {
                self.remove_member(node, topic_id, member)?;
                Value::Null
            }
            HostCall::ReadBlob { hash } => {
                let unpublished = {
                    let written = self.written();
                    let blob = written.unpublished_blob(&hash);
                    blob.map(|(blob, _)| json!(Base64(blob.bytes.0.clone())))
                };
                match unpublished {
                    Some(bytes) => bytes,
                    None => {
                        node.answer(NodeCall::Host(HostCall::ReadBlob { hash }))
                            .await?
                    }
                }
            }
            call => node.answer(NodeCall::Host(call)).await?,
        })
    }

    fn subscribe(
        &self,
        id: &TopicId,
        subscribe: impl FnOnce(&ToolStore) -> Result<Topic, StoreError>,
    ) -> Result<(), ToolNodeError> {
        let mut written = self.written();
        let is_known = written.is_subscribed(id)?;
        let topic = subscribe(&written.copy)?;
        if is_known {
            return Ok(());
        }
        if let Topic::Group { .. } = topic {
            // Until it arrives or, if it is private, someone in it adds this device.
            written.members.insert(*id, Vec::new());
        }
        self.write_later(&mut written, WhatToWrite::Subscription(topic));
        Ok(())
    }

    fn create_group(&self, topic_type: String, private: bool) -> Result<TopicId, ToolNodeError> {
        let mut written = self.written();
        let id = new_private_group_id();
        written.copy.topics.subscribe_to_group(&topic_type, id)?;
        let only_me = Member {
            member: self.me,
            access: Access::Manage,
        };
        written.members.insert(id, vec![only_me]);
        written.started_groups.insert(id, private);
        self.write_later(
            &mut written,
            WhatToWrite::NewGroup {
                id,
                topic_type,
                private,
            },
        );
        Ok(id)
    }

    /// One that has not said yet counts as private, which asks for more.
    fn is_private(&self, node: &ToolNode, id: &TopicId) -> Result<bool, ToolNodeError> {
        let written = self.written();
        if let Topic::Open { .. } = written.topic(id)? {
            return Ok(false);
        }
        if let Some(private) = written.started_groups.get(id) {
            return Ok(*private);
        }
        let open = node.topics.get(id);
        Ok(open
            .and_then(|open| open.is_private_if_known())
            .unwrap_or(true))
    }

    fn members(&self, node: &ToolNode, id: &TopicId) -> Result<Vec<Member>, ToolNodeError> {
        let written = self.written();
        if let Some(members) = written.members.get(id) {
            return Ok(members.clone());
        }
        if let Topic::Open { .. } = written.topic(id)? {
            return Err(ToolNodeError::NotAGroup(*id));
        }
        Ok(node.get_open_topic(id)?.members()?.borrow().clone())
    }

    fn members_if_manager(
        &self,
        node: &ToolNode,
        id: &TopicId,
    ) -> Result<Vec<Member>, ToolNodeError> {
        let members = self.members(node, id)?;
        match members.iter().find(|member| member.member == self.me) {
            Some(me) if me.access == Access::Manage => Ok(members),
            Some(_) => Err(ToolNodeError::MayNotManage),
            None => Err(ToolNodeError::NotInTopicYet),
        }
    }

    fn add_member(
        &self,
        node: &ToolNode,
        topic_id: TopicId,
        new_member: String,
        access: Access,
    ) -> Result<Author, ToolNodeError> {
        let mut members = self.members_if_manager(node, &topic_id)?;
        let to_add: MemberToAdd = new_member.parse()?;
        if matches!(to_add, MemberToAdd::Id(_)) && self.is_private(node, &topic_id)? {
            return Err(ToolNodeError::NeedsKeyBundle);
        }
        let member = to_add.author();
        if members.iter().any(|other| other.member == member) {
            return Err(ToolNodeError::AlreadyMember(member));
        }
        members.push(Member { member, access });
        members.sort_by_key(|member| member.member);
        let mut written = self.written();
        written.members.insert(topic_id, members);
        let what = WhatToWrite::NewMember {
            topic_id,
            new_member,
            access,
        };
        self.write_later(&mut written, what);
        Ok(member)
    }

    fn remove_member(
        &self,
        node: &ToolNode,
        topic_id: TopicId,
        member: Author,
    ) -> Result<(), ToolNodeError> {
        // Anyone may leave.
        let mut members = if member == self.me {
            self.members(node, &topic_id)?
        } else {
            self.members_if_manager(node, &topic_id)?
        };
        let members_count = members.len();
        members.retain(|other| other.member != member);
        if members.len() == members_count {
            return Err(ToolNodeError::NotAMember(member));
        }
        let mut written = self.written();
        written.members.insert(topic_id, members);
        self.write_later(
            &mut written,
            WhatToWrite::RemovedMember { topic_id, member },
        );
        Ok(())
    }

    fn check_may_write(&self, node: &ToolNode, id: &TopicId) -> Result<(), ToolNodeError> {
        let access_of_me = {
            let written = self.written();
            if let Topic::Open { .. } = written.topic(id)? {
                return Ok(());
            }
            written.members.get(id).map(|members| {
                let me = members.iter().find(|member| member.member == self.me);
                me.map(|me| me.access)
            })
        };
        match access_of_me {
            Some(Some(access)) if access.may_write() => Ok(()),
            Some(Some(_)) => Err(ToolNodeError::MayNotWrite),
            Some(None) => Err(ToolNodeError::NotInTopicYet),
            None => node.get_open_topic(id)?.check_may_write(),
        }
    }

    async fn check_can_name(
        &self,
        node: &ToolNode,
        topic_id: &TopicId,
        blobs: &[BlobHash],
    ) -> Result<(), ToolNodeError> {
        let is_private = self.is_private(node, topic_id)?;
        let published = {
            let written = self.written();
            let mut published = Vec::new();
            for blob in blobs {
                match written.unpublished_blob(blob) {
                    Some((_, for_topic)) if is_private && for_topic != Some(*topic_id) => {
                        return Err(ToolNodeError::NotStoredForPrivateGroup(*blob));
                    }
                    Some(_) => {}
                    None => published.push(*blob),
                }
            }
            published
        };
        if let Some(topic) = node.topics.get(topic_id) {
            return topic.check_can_name(&published).await;
        }
        node.topics.blobs.has_all(&published).await?;
        match published.first() {
            Some(blob) if is_private => Err(ToolNodeError::NotStoredForPrivateGroup(*blob)),
            _ => Ok(()),
        }
    }

    pub(super) fn store_blob(
        &self,
        node: &ToolNode,
        blob: InputFile,
        topic: Option<TopicId>,
    ) -> Result<BlobHash, ToolNodeError> {
        if blob.bytes.0.len() as u64 > MAX_BLOB_BYTES {
            return Err(ToolNodeError::BlobTooLarge);
        }
        let for_private_group = match &topic {
            Some(topic) => self.is_private(node, topic)?,
            None => false,
        };
        let hash = if for_private_group {
            BlobHash::of(new_private_group_id().as_bytes())
        } else {
            BlobHash::of(&blob.bytes.0)
        };
        let mut written = self.written();
        self.write_later(&mut written, WhatToWrite::Blob { hash, blob, topic });
        Ok(hash)
    }

    fn create_operation(
        &self,
        topic_id: TopicId,
        op_type: String,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<Value, ToolNodeError> {
        let mut written = self.written();
        let logged = written.copy.write_unsigned(
            &topic_id,
            &self.me,
            &op_type,
            payload.clone(),
            blobs.clone(),
        )?;
        let what = WhatToWrite::Operation {
            stand_in_hash: logged.op.hash,
            topic_id,
            op_type,
            payload,
            blobs,
        };
        self.write_later(&mut written, what);
        Ok(json!(logged))
    }
}

pub struct WritesOfNode<'a> {
    pub node: &'a ToolNode,
    pub writes: &'a UnpublishedWrites,
}

/// All that a mutation wrote, in the order it did. Gives back `output` with the
/// hashes everything got.
// TODO: publish all in one transaction once p2panda takes one from outside: each
// of these is its own, so a phone that stops halfway leaves the first. SQLite
// commits the files of several tools at once with `ATTACH`, without WAL.
pub async fn publish_in_order(
    writes: &[WritesOfNode<'_>],
    output: Value,
) -> Result<Value, ToolNodeError> {
    let mut in_order: Vec<(&ToolNode, Write)> = Vec::new();
    for WritesOfNode { node, writes } in writes {
        let written = std::mem::take(&mut writes.written().writes);
        in_order.extend(written.into_iter().map(|write| (*node, write)));
    }
    in_order.sort_by_key(|(_, write)| write.place);
    let total = in_order
        .iter()
        .filter(|(_, write)| write.what.reaches_others())
        .count();
    let mut final_hashes = FinalHashes::default();
    let mut published = 0;
    for (node, Write { what, .. }) in in_order {
        let reaches_others = what.reaches_others();
        // Boxed: it is a large future, polled deep in whatever mutates.
        match Box::pin(what.write(node, &mut final_hashes)).await {
            Ok(()) => published += usize::from(reaches_others),
            Err(why) if published == 0 => return Err(why),
            Err(why) => {
                return Err(ToolNodeError::PartlyPublished {
                    published,
                    total,
                    why: Box::new(why),
                });
            }
        }
    }
    Ok(final_hashes.put_in(output))
}

impl WhatToWrite {
    /// The rest stays in this device, and does nothing by itself.
    fn reaches_others(&self) -> bool {
        !matches!(
            self,
            WhatToWrite::Subscription(_) | WhatToWrite::Blob { .. }
        )
    }

    async fn write(
        self,
        node: &ToolNode,
        final_hashes: &mut FinalHashes,
    ) -> Result<(), ToolNodeError> {
        match self {
            WhatToWrite::Subscription(Topic::Open {
                id,
                topic_type,
                key,
            }) => {
                // Its key may be the hash of something just written, and its id
                // comes from it.
                let key: String = final_hashes.put_in_one(&key);
                let topic = node.subscribe_to_open_topic(&topic_type, &key).await?;
                final_hashes.add(id, topic.id());
            }
            WhatToWrite::Subscription(Topic::Group { id, topic_type }) => {
                node.join_group(&topic_type, id).await?;
            }
            WhatToWrite::NewGroup {
                id,
                topic_type,
                private,
            } => {
                let group = if private {
                    NewGroup::Private(id)
                } else {
                    NewGroup::Public
                };
                let topic = node.topics.create_group(&topic_type, group).await?;
                final_hashes.add(id, topic.id());
            }
            WhatToWrite::NewMember {
                topic_id,
                new_member,
                access,
            } => {
                let topic_id = final_hashes.put_in_one(&topic_id);
                let topic = node.get_open_topic(&topic_id)?;
                topic.add_member(&new_member, access).await?;
            }
            WhatToWrite::RemovedMember { topic_id, member } => {
                let topic_id = final_hashes.put_in_one(&topic_id);
                node.get_open_topic(&topic_id)?
                    .remove_member(&member)
                    .await?;
            }
            WhatToWrite::Blob { hash, blob, topic } => {
                let topic = final_hashes.put_in_one(&topic);
                let stored = node.store_blob(blob.bytes.0, &blob.mime, topic).await?;
                final_hashes.add(hash, stored);
            }
            WhatToWrite::Operation {
                stand_in_hash,
                topic_id,
                op_type,
                payload,
                blobs,
            } => {
                let payload = final_hashes.put_in(payload);
                let blobs = final_hashes.put_in_one(&blobs);
                let topic_id = final_hashes.put_in_one(&topic_id);
                let topic = node.get_open_topic(&topic_id)?;
                let signed = topic.publish(&op_type, payload, blobs).await?;
                final_hashes.add(stand_in_hash, signed);
            }
        }
        Ok(())
    }
}

/// Each with the stand-in it had before. Of a topic too, when it comes from one.
#[derive(Default)]
struct FinalHashes(Vec<(String, String)>);

impl FinalHashes {
    fn add<H: ToString + PartialEq>(&mut self, stand_in: H, hash: H) {
        if stand_in != hash {
            self.0.push((stand_in.to_string(), hash.to_string()));
        }
    }

    fn put_in_one<T: Serialize + DeserializeOwned>(&self, value: &T) -> T {
        let put_in = self.put_in(json!(value));
        serde_json::from_value(put_in).expect("a hash in place of another changes nothing else")
    }

    fn put_in(&self, value: Value) -> Value {
        if self.0.is_empty() {
            return value;
        }
        let mut json = value.to_string();
        for (stand_in, hash) in &self.0 {
            if json.contains(stand_in) {
                json = json.replace(stand_in, hash);
            }
        }
        serde_json::from_str(&json).expect("a hash in place of another leaves it JSON")
    }
}

//! A stand-in for a tool's host while it is edited: the tool on show in the
//! editor reads and writes here instead of in its network. It is the tool's
//! own store, in memory: it starts as a copy of the data the tool has on
//! this device, and what is written is validated by the draft's rules as
//! the tool's node would, so new rules can be tried by hand before anyone
//! else gets them. Nothing written here leaves the editor.
//!
//! What a store does not hold is made up beside it, since nobody else is
//! here: who is in each private topic is a list, a key bundle is any text,
//! short-lived messages go nowhere, and blobs stay in memory.

use std::{collections::HashMap, sync::Arc};

use serde_json::{Value, json};
use tool::{
    Author, BlobHash, GenesisNonce, OpHash, Tool, ToolBundle, TopicId,
    api::{Member, not_stored_for_private_topic},
};
use tool_store::{
    Call, Database, DatabaseError, HostCall, MAX_BLOB_BYTES, StoreError, ToolStore, Topic,
};

const KEY_BUNDLE_PREFIX: &str = "stand-in-key-bundle:";
/// Of the tool a draft that began from nothing is, for as long as it is
/// edited: it gets its own once it is installed.
fn nonce_of_a_new_tool() -> GenesisNonce {
    GenesisNonce::from([0; 16])
}

#[derive(thiserror::Error, Debug)]
pub enum StandInError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("{0}")]
    Refused(String),
}

impl From<DatabaseError> for StandInError {
    fn from(error: DatabaseError) -> Self {
        StandInError::Store(error.into())
    }
}

fn refused<T>(why: impl Into<String>) -> Result<T, StandInError> {
    Err(StandInError::Refused(why.into()))
}

#[derive(Clone)]
struct HeldBlob {
    bytes: Vec<u8>,
    /// What the tool said it is.
    mime: String,
    /// The private topic it was stored for, which alone can name it.
    /// Nothing is encrypted here: it is only remembered as such.
    private_topic: Option<TopicId>,
}

pub struct StandIn {
    me: Author,
    /// The version every draft comes after.
    began: Arc<Tool>,
    /// The tool's data as it was copied, which nothing is written to.
    copied: Database,
    /// The copy and what was written in the editor, by the draft's rules.
    store: ToolStore,
    blobs: HashMap<BlobHash, HeldBlob>,
    members: HashMap<TopicId, Vec<Member>>,
    spaces_started: u64,
}

/// The store of `tool` over `data`. The tool's author publishes a draft's
/// rules nowhere but here, so that what is written under them is valid.
fn store_over(tool: Arc<Tool>, data: Database) -> Result<ToolStore, StandInError> {
    let store = ToolStore::new(tool, data)?;
    store.publish_unsigned_versions()?;
    Ok(store)
}

fn has_no_rules(tool: &Tool) -> bool {
    tool.topic_types.is_empty() && tool.earlier_rules().next().is_none()
}

fn subscribe_again(store: &ToolStore, topic: &Topic) -> Result<Topic, StoreError> {
    if store.operations.is_private(&topic.topic_type)? {
        store.operations.space(&topic.topic_type, topic.id)
    } else {
        store.operations.topic(&topic.topic_type, &topic.key)
    }
}

impl StandIn {
    /// For `running`, the version of the tool this device runs, on `copied`,
    /// a copy of the data it has. `me` is the id of the person editing.
    pub fn on_a_copy(
        me: Author,
        running: Arc<Tool>,
        copied: Database,
    ) -> Result<Self, StandInError> {
        Ok(StandIn {
            me,
            store: store_over(running.clone(), copied.copy_in_memory()?)?,
            began: running,
            copied,
            blobs: HashMap::new(),
            members: HashMap::new(),
            spaces_started: 0,
        })
    }

    /// For a tool that does not exist yet, with these files and no data.
    /// Here it is `me`'s, as it will be once it is installed.
    pub fn of_a_new_tool(me: Author, files: ToolBundle) -> Result<Self, StandInError> {
        let began = files.made_by(me, nonce_of_a_new_tool()).compile();
        let began = began.map_err(|problems| StandInError::Refused(problems.to_string()))?;
        Self::on_a_copy(me, Arc::new(began), Database::open_in_memory()?)
    }

    /// Who is in a private topic the tool really has, as far as this device
    /// knows.
    pub fn set_members(&mut self, topic_id: TopicId, members: Vec<Member>) {
        self.members.insert(topic_id, members);
    }

    /// These files as the version the stand-in can run next: the one after
    /// the version it began as, whatever it runs now.
    pub fn next_version(&self, files: ToolBundle) -> ToolBundle {
        // A tool with no rules has none for a later version to carry as the
        // ones it began with: it begins again, as the same author's.
        if has_no_rules(&self.began) {
            let genesis = self.began.genesis();
            let genesis = genesis.expect("a store is only made for a tool that is someone's");
            return files.made_by(genesis.author, genesis.nonce);
        }
        files.as_version_after(&self.began)
    }

    /// The draft changed: `tool` is one `next_version` gave, compiled. With
    /// other rules, what was written here under the ones before is gone;
    /// the copied data stays, and so do the topics started here.
    // A tool on show holds the operations it has read and is only ever told
    // of new ones: whoever calls this with other rules must load the tool
    // again, or it goes on showing what is gone.
    pub fn use_tool(&mut self, tool: Arc<Tool>) -> Result<(), StandInError> {
        let rules_changed = tool.rules_hash() != self.store.tool().rules_hash();
        let data = if rules_changed {
            self.copied.copy_in_memory()?
        } else {
            self.store.copy_in_memory()?
        };
        let store = store_over(tool.clone(), data)?;
        if rules_changed {
            for topic in self.store.operations.topics()? {
                // Unless the draft dropped its type.
                let _ = subscribe_again(&store, &topic);
            }
        }
        if has_no_rules(&self.began) {
            self.began = tool;
        }
        self.store = store;
        Ok(())
    }

    /// A stand-in of its own for a render of a draft mid-change: whatever
    /// the page writes as it loads stays in the copy.
    pub fn copy(&self) -> Result<StandIn, StandInError> {
        Ok(StandIn {
            me: self.me,
            began: self.began.clone(),
            copied: self.copied.copy_in_memory()?,
            store: store_over(self.store.tool().clone(), self.store.copy_in_memory()?)?,
            blobs: self.blobs.clone(),
            members: self.members.clone(),
            spaces_started: self.spaces_started,
        })
    }

    /// A blob the tool stored in the editor, and what it said it is.
    pub fn blob(&self, hash: &BlobHash) -> Option<(Vec<u8>, String)> {
        let blob = self.blobs.get(hash)?;
        Some((blob.bytes.clone(), blob.mime.clone()))
    }

    fn is_private(&self, topic_id: &TopicId) -> Result<bool, StandInError> {
        let topic_type = self.store.operations.topic_type(topic_id)?;
        let topic_type =
            topic_type.ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
        Ok(self.store.tool().is_private(&topic_type) == Some(true))
    }

    fn access(&self, topic_id: &TopicId) -> Option<&str> {
        let members = self.members.get(topic_id)?;
        let me = members.iter().find(|member| member.member == self.me)?;
        Some(me.access.as_str())
    }

    /// Refused in a private topic this device may only read, or is not in.
    fn writes_in(&self, topic_id: &TopicId) -> Result<(), StandInError> {
        if self.is_private(topic_id)? && !matches!(self.access(topic_id), Some("write" | "manage"))
        {
            return refused("this device may not write in this private topic");
        }
        Ok(())
    }

    fn managed(&mut self, topic_id: &TopicId) -> Result<&mut Vec<Member>, StandInError> {
        if self.access(topic_id) != Some("manage") {
            return refused("this device may not manage this private topic");
        }
        Ok(self.members.entry(*topic_id).or_default())
    }

    /// Answers a call the draft makes through the tool API.
    pub fn answer(&mut self, call: Call) -> Result<Value, StandInError> {
        let call = match call {
            Call::Store(call) => return Ok(self.store.answer(call)?),
            Call::Host(call) => call,
        };
        Ok(match call {
            HostCall::Me {} => json!(self.me),
            HostCall::Topic { topic_type, key } => {
                json!(self.store.operations.topic(&topic_type, &key)?.id)
            }
            HostCall::StoreBlob {
                bytes,
                mime,
                options,
            } => json!(self.store_blob(bytes.0, mime, options.topic)?),
            HostCall::CreateOperation {
                topic_id,
                op_type,
                payload,
                options,
            } => json!(self.create_operation(topic_id, &op_type, payload, options.blobs)?),
            // Validated as the tool's node would. There is nobody else here
            // to receive it.
            HostCall::SendEphemeral {
                topic_id,
                message_type,
                payload,
            } => {
                self.writes_in(&topic_id)?;
                self.store
                    .outgoing_ephemeral(&topic_id, &message_type, payload)?;
                Value::Null
            }
            HostCall::CreateSpace { topic_type } => json!(self.create_space(&topic_type)?),
            // Here nobody is in it to add this device, so it stays empty.
            HostCall::JoinSpace {
                topic_type,
                topic_id,
            } => {
                self.store.operations.space(&topic_type, topic_id)?;
                self.members.entry(topic_id).or_default();
                json!(topic_id)
            }
            HostCall::GetMembers { topic_id } => {
                self.is_private(&topic_id)?;
                json!(self.members.get(&topic_id).cloned().unwrap_or_default())
            }
            HostCall::MyKeyBundle {} => json!(format!("{KEY_BUNDLE_PREFIX}{}", self.me)),
            HostCall::AddMember {
                topic_id,
                key_bundle,
                access,
            } => json!(self.add_member(&topic_id, &key_bundle, access)?),
            HostCall::RemoveMember { topic_id, member } => {
                let members = self.managed(&topic_id)?;
                members.retain(|other| other.member != member);
                Value::Null
            }
        })
    }

    fn store_blob(
        &mut self,
        bytes: Vec<u8>,
        mime: String,
        topic: Option<TopicId>,
    ) -> Result<BlobHash, StandInError> {
        if bytes.len() as u64 > MAX_BLOB_BYTES {
            return refused(format!("a blob may weigh {MAX_BLOB_BYTES} bytes"));
        }
        let private_topic = match topic {
            Some(topic) if self.is_private(&topic)? => Some(topic),
            _ => None,
        };
        let hash = BlobHash::of(&bytes);
        let blob = HeldBlob {
            bytes,
            mime,
            private_topic,
        };
        self.blobs.insert(hash, blob);
        Ok(hash)
    }

    /// As the person editing, by the draft's rules.
    fn create_operation(
        &mut self,
        topic_id: TopicId,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<OpHash, StandInError> {
        self.writes_in(&topic_id)?;
        let in_private_topic = self.is_private(&topic_id)?;
        for blob in &blobs {
            let Some(held) = self.blobs.get(blob) else {
                return refused(format!("the blob {blob} is not on this device"));
            };
            if in_private_topic && held.private_topic != Some(topic_id) {
                return refused(not_stored_for_private_topic(blob));
            }
        }
        let store = &self.store;
        Ok(store.write_unsigned(&topic_id, &self.me, op_type, payload, blobs)?)
    }

    fn create_space(&mut self, topic_type: &str) -> Result<TopicId, StandInError> {
        self.spaces_started += 1;
        let started = format!("stand-in-space:{}:{}", self.me, self.spaces_started);
        let topic_id = TopicId::of(started.as_bytes());
        self.store.operations.space(topic_type, topic_id)?;
        let first = Member {
            member: self.me,
            access: "manage".to_string(),
        };
        self.members.insert(topic_id, vec![first]);
        Ok(topic_id)
    }

    /// Any text stands for a key bundle: whoever goes by it is the member.
    fn add_member(
        &mut self,
        topic_id: &TopicId,
        key_bundle: &str,
        access: String,
    ) -> Result<Author, StandInError> {
        if !["read", "write", "manage"].contains(&access.as_str()) {
            return refused(format!("{access} is not read, write or manage"));
        }
        let members = self.managed(topic_id)?;
        let member = match key_bundle.strip_prefix(KEY_BUNDLE_PREFIX) {
            Some(member) => match member.parse() {
                Ok(member) => member,
                Err(_) => return refused("that is not a key bundle"),
            },
            None => Author::stand_in(key_bundle),
        };
        members.retain(|other| other.member != member);
        members.push(Member { member, access });
        Ok(member)
    }
}

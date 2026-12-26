//! A simulated backend for a tool while it is edited: the tool on show in the
//! editor reads and writes here instead of in its network. It is the tool's
//! own store, in memory: it starts as a copy of the data the tool has on
//! this device, and what is written is validated by the draft's rules as
//! the tool's node would, so new rules can be tried by hand before anyone
//! else gets them. Nothing written here leaves the editor.
//!
//! What a store does not hold is made up beside it, since nobody else is
//! here: who is in each private topic is a list, a key bundle is any text,
//! short-lived messages go nowhere, and blobs stay in memory.

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tool::{
    Author, BlobHash, Op, OpHash, Tool, ToolId, TopicId,
    api::{
        Access, ApiCall, Base64, CallToOtherTools, CalledTool, CalledToolResult, HostCall, Member,
        NodeCall, NotStoredForPrivateTopic,
    },
    functions::{CallError, OtherToolsError, ToolFunction},
};
use tool_node::NodeEvent;
use tool_store::{
    Database, EphemeralRefusal, MAX_BLOB_BYTES, ReceivedOp, StoreError, ToolStore, Topic,
};

const KEY_BUNDLE_PREFIX: &str = "simulated-key-bundle:";

/// How long the code of a function being tried may run.
const TRIED_FUNCTION_LIMIT: Duration = Duration::from_secs(30);

#[derive(thiserror::Error, Debug)]
pub enum SimulatedBackendError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Ephemeral(#[from] EphemeralRefusal),
    #[error("{0}")]
    Refused(String),
}

fn refused<T>(why: impl Into<String>) -> Result<T, SimulatedBackendError> {
    Err(SimulatedBackendError::Refused(why.into()))
}

#[derive(Clone)]
struct SimulatedBlob {
    bytes: Vec<u8>,
    /// What the tool said it is.
    mime: String,
    /// The private topic it was stored for, which alone can name it.
    /// Nothing is encrypted here: it is only remembered as such.
    private_topic: Option<TopicId>,
}

pub struct SimulatedBackend {
    me: Author,
    /// The tool's data as it was copied, which nothing is written to.
    copied: Database,
    /// The copy and what was written in the editor, by the draft's rules.
    store: ToolStore,
    blobs: HashMap<BlobHash, SimulatedBlob>,
    members: HashMap<TopicId, Vec<Member>>,
    created_private_topics_count: u64,
}

/// The store of `tool` over `data`. The tool's author publishes a draft's
/// rules nowhere but here, so that what is written under them is valid.
fn open_store_with_draft_rules(
    tool: Arc<Tool>,
    data: Database,
) -> Result<ToolStore, SimulatedBackendError> {
    let store = ToolStore::new(tool, data)?;
    store.publish_unsigned_versions()?;
    Ok(store)
}

fn subscribe_again(store: &ToolStore, topic: &Topic) -> Result<Topic, StoreError> {
    match topic {
        Topic::Space { id, topic_type } => store.topics.subscribe_to_private_topic(topic_type, *id),
        Topic::Public {
            topic_type, key, ..
        } => store.topics.subscribe_to_public_topic(topic_type, key),
    }
}

/// What a call the draft made answered, and what it changed in the store as
/// a tool's node would tell it.
pub struct AnswerWithEvents {
    pub value: Value,
    pub events: Vec<NodeEvent>,
}

impl SimulatedBackend {
    /// For `tool` as this device runs it, or as it made it, on `copied`, a copy
    /// of the data it has. `me` is the id of the person editing.
    pub fn new(
        me: Author,
        tool: Arc<Tool>,
        copied: Database,
    ) -> Result<Self, SimulatedBackendError> {
        Ok(SimulatedBackend {
            me,
            store: open_store_with_draft_rules(tool, copied.copy_in_memory()?)?,
            copied,
            blobs: HashMap::new(),
            members: HashMap::new(),
            created_private_topics_count: 0,
        })
    }

    /// Who is in a private topic the tool really has, as far as this device
    /// knows.
    pub fn set_members(&mut self, topic_id: TopicId, members: Vec<Member>) {
        self.members.insert(topic_id, members);
    }

    /// The draft changed: `tool` is its next version, compiled. With
    /// other rules, what was written here under the ones before is gone;
    /// the copied data stays, and so do the topics started here.
    // A tool on show holds the operations it has read and is only ever told
    // of new ones: whoever calls this with other rules must load the tool
    // again, or it goes on showing what is gone.
    pub fn switch_to_version(&mut self, tool: Arc<Tool>) -> Result<(), SimulatedBackendError> {
        let rules_changed = tool.rules_hash() != self.store.tool().rules_hash();
        let data = if rules_changed {
            self.copied.copy_in_memory()?
        } else {
            self.store.copy_in_memory()?
        };
        let store = open_store_with_draft_rules(tool, data)?;
        if rules_changed {
            for topic in self.store.topics.subscribed()? {
                // Unless the draft dropped its type.
                let _ = subscribe_again(&store, &topic);
            }
        }
        self.store = store;
        Ok(())
    }

    /// For what the coding model sees of `tool` as it runs, which is never
    /// the person's data: `tool` with what its scenarios write in the topic
    /// that everyone shares of each type, and nothing else.
    pub fn with_scenario_data(tool: Arc<Tool>) -> Result<SimulatedBackend, SimulatedBackendError> {
        let me = Author::fictional("someone");
        let backend = SimulatedBackend::new(me, tool.clone(), Database::open_in_memory()?)?;
        for (topic_type, operations) in tool.scenario_operations() {
            // Those of a private topic would take members and a space.
            if tool.is_private(&topic_type) != Some(false) {
                continue;
            }
            let topic = backend
                .store
                .topics
                .subscribe_to_public_topic(&topic_type, "")?;
            let mut log_lengths: HashMap<Author, u64> = HashMap::new();
            for (timestamp, (hash, written)) in (0..).zip(operations) {
                let log_length = log_lengths.entry(written.author).or_default();
                let op = Op {
                    hash,
                    timestamp,
                    written,
                };
                let seq = *log_length;
                backend
                    .store
                    .receive(&topic.id(), &ReceivedOp { seq, op })?;
                *log_length += 1;
            }
        }
        Ok(backend)
    }

    /// The draft as it runs here.
    pub fn tool(&self) -> &Arc<Tool> {
        self.store.tool()
    }

    /// A blob the tool stored in the editor, and what it said it is.
    pub fn blob(&self, hash: &BlobHash) -> Option<(Vec<u8>, String)> {
        let blob = self.blobs.get(hash)?;
        Some((blob.bytes.clone(), blob.mime.clone()))
    }

    fn is_private(&self, topic_id: &TopicId) -> Result<bool, SimulatedBackendError> {
        let topic_type = self.store.topics.topic_type(topic_id)?;
        let topic_type =
            topic_type.ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
        Ok(self.store.tool().is_private(&topic_type) == Some(true))
    }

    fn access(&self, topic_id: &TopicId) -> Option<Access> {
        let members = self.members.get(topic_id)?;
        let me = members.iter().find(|member| member.member == self.me)?;
        Some(me.access)
    }

    /// Refused in a private topic this device may only read, or is not in.
    fn check_may_write(&self, topic_id: &TopicId) -> Result<(), SimulatedBackendError> {
        if self.is_private(topic_id)? && !self.access(topic_id).is_some_and(Access::may_write) {
            return refused("this device may not write in this private topic");
        }
        Ok(())
    }

    fn members_if_manager(
        &mut self,
        topic_id: &TopicId,
    ) -> Result<&mut Vec<Member>, SimulatedBackendError> {
        if self.access(topic_id) != Some(Access::Manage) {
            return refused("this device may not manage this private topic");
        }
        Ok(self.members.entry(*topic_id).or_default())
    }

    /// What the draft gets for calling other tools, as one made-up tool answers:
    /// none of the person's data in the others comes into an editor, where
    /// the coding model could get to see it.
    fn call_made_up_tool(&self, call: &CallToOtherTools) -> Result<Value, String> {
        let definition = self.tool().external_function_called(call)?;
        let (CallToOtherTools::CallOne { input, .. } | CallToOtherTools::CallAll { input, .. }) =
            call;
        definition
            .input
            .check(input)
            .map_err(|mismatch| CallError::Input(mismatch).to_string())?;
        let output = tool_fuzzer::example_of(&definition.output)
            .ok_or("its outputSchema allows nothing that can be made up: give it examples")?;
        if let CallToOtherTools::CallOne { .. } = call {
            return Ok(output);
        }
        let tool = CalledTool {
            id: ToolId::of(b"made-up tool"),
            name: "Exemple".to_string(),
        };
        let result = Ok(output);
        Ok(json!([CalledToolResult { tool, result }]))
    }

    /// Answers a call the draft makes through the tool API.
    pub fn answer(&mut self, call: ApiCall) -> Result<AnswerWithEvents, SimulatedBackendError> {
        let call = match call {
            ApiCall::ToNode(call) => call,
            ApiCall::ToOtherTools(call) => {
                let value = self
                    .call_made_up_tool(&call)
                    .map_err(SimulatedBackendError::Refused)?;
                return Ok(AnswerWithEvents {
                    value,
                    events: Vec::new(),
                });
            }
        };
        let mut store_events = self.store.events();
        let members_of = match &call {
            NodeCall::Host(
                HostCall::AddMember { topic_id, .. } | HostCall::RemoveMember { topic_id, .. },
            ) => Some(*topic_id),
            _ => None,
        };
        let value = self.answer_without_events(call)?;
        let events = std::iter::from_fn(|| store_events.try_recv().ok())
            .map(NodeEvent::Store)
            .chain(members_of.map(NodeEvent::MembersChanged))
            .collect();
        Ok(AnswerWithEvents { value, events })
    }

    /// Runs the code of `function` on what is here, and gives its output.
    pub fn try_function(
        self,
        function: &ToolFunction,
        input: &Value,
    ) -> Result<Value, SimulatedBackendError> {
        let backend = RefCell::new(self);
        let node = |call: NodeCall| {
            let answered = backend.borrow_mut().answer_without_events(call);
            answered.map_err(|error| error.to_string())
        };
        let other_tools = |call: CallToOtherTools| {
            let made_up = backend.borrow().call_made_up_tool(&call);
            made_up.map_err(OtherToolsError::Failed)
        };
        let deadline = Instant::now() + TRIED_FUNCTION_LIMIT;
        let executed = function
            .execute(input, &node, &other_tools, deadline)
            .map_err(|error| SimulatedBackendError::Refused(error.to_string()))?;
        for operation in executed.operations_to_create {
            let create_operation = NodeCall::Host(operation.into());
            backend
                .borrow_mut()
                .answer_without_events(create_operation)?;
        }
        Ok(executed.output)
    }

    fn answer_without_events(&mut self, call: NodeCall) -> Result<Value, SimulatedBackendError> {
        let call = match call {
            NodeCall::Store(call) => return Ok(self.store.answer_store_call(call)?),
            NodeCall::Host(call) => call,
        };
        Ok(match call {
            HostCall::Me {} => json!(self.me),
            HostCall::Manifest {} => json!(self.store.tool().manifest()),
            HostCall::Topic { topic_type, key } => {
                json!(
                    self.store
                        .topics
                        .subscribe_to_public_topic(&topic_type, &key)?
                        .id()
                )
            }
            HostCall::StoreBlob {
                bytes,
                mime,
                options,
            } => json!(self.store_blob(bytes.0, mime, options.topic)?),
            HostCall::ReadBlob { hash } => match self.blob(&hash) {
                Some((bytes, _)) => json!(Base64(bytes)),
                None => return refused(format!("the blob {hash} is not on this device")),
            },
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
                self.check_may_write(&topic_id)?;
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
                self.store
                    .topics
                    .subscribe_to_private_topic(&topic_type, topic_id)?;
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
                let members = self.members_if_manager(&topic_id)?;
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
    ) -> Result<BlobHash, SimulatedBackendError> {
        if bytes.len() as u64 > MAX_BLOB_BYTES {
            return refused(format!("a blob may weigh {MAX_BLOB_BYTES} bytes"));
        }
        let private_topic = match topic {
            Some(topic) if self.is_private(&topic)? => Some(topic),
            _ => None,
        };
        let hash = BlobHash::of(&bytes);
        let blob = SimulatedBlob {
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
    ) -> Result<OpHash, SimulatedBackendError> {
        self.check_may_write(&topic_id)?;
        let in_private_topic = self.is_private(&topic_id)?;
        for blob in &blobs {
            let Some(blob_here) = self.blobs.get(blob) else {
                return refused(format!("the blob {blob} is not on this device"));
            };
            if in_private_topic && blob_here.private_topic != Some(topic_id) {
                return refused(NotStoredForPrivateTopic(*blob).to_string());
            }
        }
        let store = &self.store;
        Ok(store.write_unsigned(&topic_id, &self.me, op_type, payload, blobs)?)
    }

    fn create_space(&mut self, topic_type: &str) -> Result<TopicId, SimulatedBackendError> {
        self.created_private_topics_count += 1;
        let started = format!(
            "simulated-space:{}:{}",
            self.me, self.created_private_topics_count
        );
        let topic_id = TopicId::of(started.as_bytes());
        self.store
            .topics
            .subscribe_to_private_topic(topic_type, topic_id)?;
        let first = Member {
            member: self.me,
            access: Access::Manage,
        };
        self.members.insert(topic_id, vec![first]);
        Ok(topic_id)
    }

    /// Any text stands for a key bundle: whoever goes by it is the member.
    fn add_member(
        &mut self,
        topic_id: &TopicId,
        key_bundle: &str,
        access: Access,
    ) -> Result<Author, SimulatedBackendError> {
        let members = self.members_if_manager(topic_id)?;
        let member = match key_bundle.strip_prefix(KEY_BUNDLE_PREFIX) {
            Some(member) => match member.parse() {
                Ok(member) => member,
                Err(_) => return refused("that is not a key bundle"),
            },
            None => Author::fictional(key_bundle),
        };
        members.retain(|other| other.member != member);
        members.push(Member { member, access });
        Ok(member)
    }
}

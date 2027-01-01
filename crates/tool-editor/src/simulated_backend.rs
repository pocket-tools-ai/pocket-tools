//! The tool on show in the editor reads and writes here, in a copy of its data in
//! memory: nothing written leaves the editor. What a store does not hold (members,
//! key bundles, short-lived messages, blobs) is made up beside it.

use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tool::{
    Author, BlobHash, Op, PreferredLanguages, Tool, ToolId, TopicId,
    api::{
        Access, ApiCall, Base64, CallToOtherTools, CalledTool, CalledToolResult, HostCall,
        InputFile, LoggedOp, Member, NodeCall, NotStoredForPrivateGroup,
        ONLY_OWN_CODE_CALLS_OTHER_TOOLS, OwnCodeCall,
    },
    queries_and_mutations::{
        BlobToStore, BytesOfBlob, CallOfMutation, CodeError, Definition, OtherToolsError,
        Surroundings, files_named_in,
    },
};
use tool_node::NodeEvent;
use tool_store::{
    Database, EphemeralRefusal, MAX_BLOB_BYTES, ReceivedOp, StoreError, ToolStore, Topic,
};

const KEY_BUNDLE_PREFIX: &str = "simulated-key-bundle:";

const CODE_LIMIT: Duration = Duration::from_secs(30);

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
    mime: String,
    /// Only remembered: nothing is encrypted here.
    private_group: Option<TopicId>,
}

/// Whoever joins one here finds nobody who says it is public.
#[derive(Clone)]
pub struct SimulatedGroup {
    pub is_private: bool,
    pub members: Vec<Member>,
}

pub struct SimulatedBackend {
    me: Author,
    copied: Database,
    store: ToolStore,
    blobs: HashMap<BlobHash, SimulatedBlob>,
    groups: HashMap<TopicId, SimulatedGroup>,
    created_groups_count: u64,
}

/// Published nowhere but here, so that what is written under them is valid.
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
        Topic::Group { id, topic_type } => store.topics.subscribe_to_group(topic_type, *id),
        Topic::Open {
            topic_type, key, ..
        } => store.topics.subscribe_to_open_topic(topic_type, key),
    }
}

pub struct AnswerWithEvents {
    pub value: Value,
    pub events: Vec<NodeEvent>,
}

fn changes_members_of(call: &NodeCall) -> Option<TopicId> {
    match call {
        NodeCall::Host(
            HostCall::AddMember { topic_id, .. } | HostCall::RemoveMember { topic_id, .. },
        ) => Some(*topic_id),
        _ => None,
    }
}

/// None of the person's data in other tools comes into an editor, where the
/// coding model could get to see it.
fn call_made_up_tool(call: &CallToOtherTools, definition: &Definition) -> Result<Value, String> {
    let fits = definition.input.check(call.input());
    fits.map_err(|mismatch| CodeError::Input(mismatch).to_string())?;
    let output = tool_fuzzer::example_of(&definition.output)
        .ok_or("its outputSchema allows nothing that can be made up: give it examples")?;
    let CallToOtherTools::QueryTools { .. } = call else {
        return Ok(output);
    };
    let tool = CalledTool {
        id: ToolId::of(b"made-up tool"),
        name: "Exemple".to_string(),
    };
    let result = Ok(output);
    Ok(json!([CalledToolResult { tool, result }]))
}

impl SimulatedBackend {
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
            groups: HashMap::new(),
            created_groups_count: 0,
        })
    }

    pub fn set_group(&mut self, topic_id: TopicId, group: SimulatedGroup) {
        self.groups.insert(topic_id, group);
    }

    /// With other rules, what was written here under the ones before is gone; the
    /// copied data stays, and so do the topics started here.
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

    /// For what the coding model sees of `tool` as it runs, which must never be the
    /// person's data.
    pub fn with_scenario_data(tool: Arc<Tool>) -> Result<SimulatedBackend, SimulatedBackendError> {
        let me = Author::fictional("someone");
        let backend = SimulatedBackend::new(me, tool.clone(), Database::open_in_memory()?)?;
        for (topic_type, operations) in tool.scenario_operations() {
            // Those of a group would take members.
            if tool.is_group(&topic_type) != Some(false) {
                continue;
            }
            let topic = backend
                .store
                .topics
                .subscribe_to_open_topic(&topic_type, "")?;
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

    pub fn tool(&self) -> &Arc<Tool> {
        self.store.tool()
    }

    pub fn blob(&self, hash: &BlobHash) -> Option<(Vec<u8>, String)> {
        let blob = self.blobs.get(hash)?;
        Some((blob.bytes.clone(), blob.mime.clone()))
    }

    fn is_group(&self, topic_id: &TopicId) -> Result<bool, SimulatedBackendError> {
        let topic_type = self.store.topics.topic_type(topic_id)?;
        let topic_type =
            topic_type.ok_or_else(|| StoreError::UnknownTopic(topic_id.to_string()))?;
        Ok(self.store.tool().is_group(&topic_type) == Some(true))
    }

    fn is_private(&self, topic_id: &TopicId) -> Result<bool, SimulatedBackendError> {
        let group = self.groups.get(topic_id);
        Ok(self.is_group(topic_id)? && group.is_none_or(|group| group.is_private))
    }

    fn access(&self, topic_id: &TopicId) -> Option<Access> {
        let group = self.groups.get(topic_id)?;
        let me = group
            .members
            .iter()
            .find(|member| member.member == self.me)?;
        Some(me.access)
    }

    fn check_may_write(&self, topic_id: &TopicId) -> Result<(), SimulatedBackendError> {
        if self.is_group(topic_id)? && !self.access(topic_id).is_some_and(Access::may_write) {
            return refused("this device may not write in this group");
        }
        Ok(())
    }

    fn members(&mut self, topic_id: &TopicId) -> Result<&mut Vec<Member>, SimulatedBackendError> {
        match self.groups.get_mut(topic_id) {
            Some(group) => Ok(&mut group.members),
            None => refused(format!("{topic_id} is not a group: it has no members")),
        }
    }

    fn members_if_manager(
        &mut self,
        topic_id: &TopicId,
    ) -> Result<&mut Vec<Member>, SimulatedBackendError> {
        if self.access(topic_id) != Some(Access::Manage) {
            return refused("this device may not manage this group");
        }
        self.members(topic_id)
    }

    pub fn answer(&mut self, call: ApiCall) -> Result<AnswerWithEvents, SimulatedBackendError> {
        let call = match call {
            ApiCall::ToNode(call) => call,
            // A draft would fill itself with made-up data.
            ApiCall::ClonedFrom => {
                return Ok(AnswerWithEvents {
                    value: Value::Null,
                    events: Vec::new(),
                });
            }
            ApiCall::HttpRequest(_) | ApiCall::ExternalPage(_) => {
                return Err(SimulatedBackendError::Refused(
                    "there is no network while the tool is checked".to_string(),
                ));
            }
            ApiCall::ToOwnCode(call) => {
                // It may take as long as its code does.
                return tokio::task::block_in_place(|| self.run_own_code(call));
            }
            ApiCall::ToOtherTools(_) => {
                return refused(ONLY_OWN_CODE_CALLS_OTHER_TOOLS);
            }
        };
        let mut store_events = self.store.events();
        let members_of = changes_members_of(&call);
        let value = self.answer_without_events(call)?;
        let events = std::iter::from_fn(|| store_events.try_recv().ok())
            .map(NodeEvent::Store)
            .chain(members_of.map(NodeEvent::MembersChanged))
            .collect();
        Ok(AnswerWithEvents { value, events })
    }

    fn run_own_code(
        &mut self,
        call: OwnCodeCall,
    ) -> Result<AnswerWithEvents, SimulatedBackendError> {
        let tool = self.tool().clone();
        let texts = tool.texts_for(&PreferredLanguages::default());
        let other_tools = |call: CallToOtherTools, definition: &Definition| {
            call_made_up_tool(&call, definition).map_err(OtherToolsError::Failed)
        };
        let surroundings = Surroundings {
            own_queries: tool.queries(),
            other_tools: &other_tools,
            texts: &texts,
            deadline: Instant::now() + CODE_LIMIT,
        };
        let failed = |error: CodeError| SimulatedBackendError::Refused(error.to_string());
        match call {
            OwnCodeCall::UnfollowQuery { .. } => Ok(AnswerWithEvents {
                value: Value::Null,
                events: Vec::new(),
            }),
            OwnCodeCall::Query { name, input, .. } => {
                let Some(query) = tool.queries().get(name.as_str()) else {
                    return refused(format!("this tool has no queries/{name}/"));
                };
                let backend = RefCell::new(self);
                let node = |call: NodeCall| {
                    let answered = backend.borrow_mut().answer_without_events(call);
                    answered.map_err(|error| error.to_string())
                };
                let reads = RefCell::new(BTreeSet::new());
                let note = |read| {
                    reads.borrow_mut().insert(read);
                };
                let output = query
                    .execute(&input, &node, &note, surroundings)
                    .map_err(failed)?;
                Ok(AnswerWithEvents {
                    value: json!({ "output": output, "reads": *reads.borrow() }),
                    events: Vec::new(),
                })
            }
            OwnCodeCall::Mutate { name, input, files } => {
                let Some(mutation) = tool.mutations().get(name.as_str()) else {
                    return refused(format!("this tool has no mutations/{name}/"));
                };
                // Kept only if all of it went well.
                let changed = RefCell::new(self.copy()?);
                let mut store_events = changed.borrow().store.events();
                let members_changed = RefCell::new(Vec::new());
                let answer_call = |call: CallOfMutation| {
                    let mut changed = changed.borrow_mut();
                    let answered = match call {
                        CallOfMutation::StoreBlob(blob) => {
                            changed.store_blob_of_mutation(blob, &input, &files)
                        }
                        CallOfMutation::ToNode(call) => {
                            members_changed
                                .borrow_mut()
                                .extend(changes_members_of(&call));
                            changed.answer_mutation(call)
                        }
                    };
                    answered.map_err(|error| error.to_string())
                };
                let value = mutation
                    .execute(&input, &answer_call, surroundings)
                    .map_err(failed)?;
                *self = changed.into_inner();
                let events = std::iter::from_fn(|| store_events.try_recv().ok())
                    .map(NodeEvent::Store)
                    .chain(
                        members_changed
                            .into_inner()
                            .into_iter()
                            .map(NodeEvent::MembersChanged),
                    )
                    .collect();
                Ok(AnswerWithEvents { value, events })
            }
        }
    }

    fn copy(&self) -> Result<SimulatedBackend, SimulatedBackendError> {
        Ok(SimulatedBackend {
            me: self.me,
            copied: self.copied.copy_in_memory()?,
            store: ToolStore::new(self.tool().clone(), self.store.copy_in_memory()?)?,
            blobs: self.blobs.clone(),
            groups: self.groups.clone(),
            created_groups_count: self.created_groups_count,
        })
    }

    fn store_blob_of_mutation(
        &mut self,
        BlobToStore { bytes, topic }: BlobToStore,
        input: &Value,
        files: &[InputFile],
    ) -> Result<Value, SimulatedBackendError> {
        let InputFile { bytes, mime } = match bytes {
            BytesOfBlob::Given(given) => given,
            BytesOfBlob::InputFile(place) => {
                let file = files
                    .get(place)
                    .filter(|_| files_named_in(input).contains(&place));
                let Some(file) = file else {
                    return refused("the input has no such file");
                };
                file.clone()
            }
        };
        Ok(json!(self.store_blob(bytes.0, mime, topic)?))
    }

    fn answer_mutation(&mut self, call: NodeCall) -> Result<Value, SimulatedBackendError> {
        if let NodeCall::Host(HostCall::CreateOperation {
            topic_id,
            op_type,
            payload,
            options,
        }) = call
        {
            let written = self.create_operation(topic_id, &op_type, payload, options.blobs)?;
            return Ok(json!(written));
        }
        self.answer_without_events(call)
    }

    /// Runs, on what the tool's scenarios write, the query or mutation in
    /// `folder`, such as `queries/list`. Nothing it writes is kept.
    pub fn try_code(
        tool: Arc<Tool>,
        folder: &str,
        input: Value,
    ) -> Result<Value, SimulatedBackendError> {
        let call = match folder.split_once('/') {
            Some(("queries", name)) => OwnCodeCall::Query {
                name: name.to_string(),
                input,
                followed_as: None,
            },
            Some(("mutations", name)) => OwnCodeCall::Mutate {
                name: name.to_string(),
                input,
                files: Vec::new(),
            },
            _ => return refused(format!("{folder} is not in queries/ nor in mutations/")),
        };
        let is_query = matches!(call, OwnCodeCall::Query { .. });
        let mut answered = SimulatedBackend::with_scenario_data(tool)?.run_own_code(call)?;
        Ok(if is_query {
            answered.value["output"].take()
        } else {
            answered.value
        })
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
                        .subscribe_to_open_topic(&topic_type, &key)?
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
            } => {
                let written = self.create_operation(topic_id, &op_type, payload, options.blobs)?;
                json!(written.op.hash)
            }
            // Only validated: nobody else is here to receive it.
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
            HostCall::CreateGroup {
                topic_type,
                options,
            } => json!(self.create_group(&topic_type, options.private)?),
            // Here nobody is in it to add this device, so it stays empty.
            HostCall::JoinGroup {
                topic_type,
                topic_id,
            } => {
                self.store
                    .topics
                    .subscribe_to_group(&topic_type, topic_id)?;
                self.groups.entry(topic_id).or_insert(SimulatedGroup {
                    is_private: true,
                    members: Vec::new(),
                });
                json!(topic_id)
            }
            HostCall::GetMembers { topic_id } => {
                // Without its members at hand, it shows as nobody's.
                if !self.is_group(&topic_id)? {
                    return refused(format!("{topic_id} is not a group: it has no members"));
                }
                let group = self.groups.get(&topic_id);
                json!(group.map(|group| &group.members[..]).unwrap_or_default())
            }
            HostCall::MyKeyBundle {} => json!(format!("{KEY_BUNDLE_PREFIX}{}", self.me)),
            HostCall::AddMember {
                topic_id,
                member,
                access,
            } => json!(self.add_member(&topic_id, &member, access)?),
            HostCall::RemoveMember { topic_id, member } => {
                // Anyone may leave.
                let members = if member == self.me {
                    self.members(&topic_id)?
                } else {
                    self.members_if_manager(&topic_id)?
                };
                let members_count = members.len();
                members.retain(|other| other.member != member);
                if members.len() == members_count {
                    return refused(format!("{member} is not in this group"));
                }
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
        let private_group = match topic {
            Some(topic) if self.is_private(&topic)? => Some(topic),
            _ => None,
        };
        let hash = BlobHash::of(&bytes);
        let blob = SimulatedBlob {
            bytes,
            mime,
            private_group,
        };
        self.blobs.insert(hash, blob);
        Ok(hash)
    }

    fn create_operation(
        &mut self,
        topic_id: TopicId,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<LoggedOp, SimulatedBackendError> {
        self.check_may_write(&topic_id)?;
        let in_private_group = self.is_private(&topic_id)?;
        for blob in &blobs {
            let Some(blob_here) = self.blobs.get(blob) else {
                return refused(format!("the blob {blob} is not on this device"));
            };
            if in_private_group && blob_here.private_group != Some(topic_id) {
                return refused(NotStoredForPrivateGroup(*blob).to_string());
            }
        }
        let store = &self.store;
        let written = store.write_unsigned(&topic_id, &self.me, op_type, payload, blobs)?;
        Ok(written)
    }

    fn create_group(
        &mut self,
        topic_type: &str,
        is_private: bool,
    ) -> Result<TopicId, SimulatedBackendError> {
        self.created_groups_count += 1;
        let started = format!("simulated-group:{}:{}", self.me, self.created_groups_count);
        let topic_id = TopicId::of(started.as_bytes());
        self.store.topics.subscribe_to_group(topic_type, topic_id)?;
        let first = Member {
            member: self.me,
            access: Access::Manage,
        };
        let group = SimulatedGroup {
            is_private,
            members: vec![first],
        };
        self.groups.insert(topic_id, group);
        Ok(topic_id)
    }

    /// Any text that is nobody's id stands for a key bundle.
    fn add_member(
        &mut self,
        topic_id: &TopicId,
        new_member: &str,
        access: Access,
    ) -> Result<Author, SimulatedBackendError> {
        let is_private = self.is_private(topic_id)?;
        let members = self.members_if_manager(topic_id)?;
        let member = match new_member.strip_prefix(KEY_BUNDLE_PREFIX) {
            Some(member) => match member.parse() {
                Ok(member) => member,
                Err(_) => return refused("that is not a key bundle"),
            },
            None => match new_member.parse() {
                Ok(_) if is_private => {
                    return refused(
                        "a private group needs the key bundle of whoever is added, not only their id",
                    );
                }
                Ok(member) => member,
                Err(_) => Author::fictional(new_member),
            },
        };
        if members.iter().any(|other| other.member == member) {
            return refused(format!("{member} is in this group already"));
        }
        members.push(Member { member, access });
        Ok(member)
    }
}

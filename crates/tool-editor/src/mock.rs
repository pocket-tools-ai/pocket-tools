//! A stand-in for a tool's backend while it is edited: the tool on show in
//! the editor reads and writes here, in memory, instead of in its network.
//! It starts with a copy of the data the tool has on this device, and
//! judges what is written by the draft's rules, so new rules can be tried by
//! hand before anyone else gets them. Nothing written here leaves the
//! editor. It answers the calls of the tool API, as the tool's node does.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use serde_json::{Value, json};
use tool::{
    BlobHash, Op, Playground, Tool,
    api::{Log, LoggedOp, Member, TopicLog, log_author},
};
use tool_store::{Call, HostCall, StoreCall};

/// What a short-lived message may weigh as JSON, as in the app.
const MAX_EPHEMERAL_BYTES: usize = 4 * 1024;
/// What a blob may weigh, as in the app.
const MAX_BLOB_BYTES: usize = 16 * 1024 * 1024;
const KEY_BUNDLE_PREFIX: &str = "mock-key-bundle:";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MockTopic {
    pub id: String,
    pub topic_type: String,
    pub key: String,
}

#[derive(Clone)]
struct Held {
    topic: MockTopic,
    ops: Vec<Op>,
    /// How many of `ops`, the first ones, are copies of what the tool really
    /// has: those stay whatever the draft's rules become, and the rest go
    /// when they change.
    copied: usize,
    /// Who is in it, if it is private.
    members: Vec<Member>,
}

/// Cloned for a render of a draft mid-change, which runs on a copy of its own:
/// whatever the page writes as it loads stays in the copy.
#[derive(Clone)]
pub struct MockBackend {
    me: String,
    /// What the tool stored in the editor.
    blobs: HashMap<BlobHash, MockBlob>,
    /// The draft, compiled as the version it would become.
    tool: Arc<Tool>,
    topics: Vec<Held>,
    made: u64,
}

#[derive(Clone)]
struct MockBlob {
    bytes: Vec<u8>,
    /// What the tool said it is.
    mime: String,
    /// The private topic it was stored for, which alone can name it.
    private_topic: Option<String>,
}

fn hex(hash: blake3::Hash) -> String {
    hash.to_hex().to_string()
}

fn now_micros() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_micros() as u64)
}

/// The topic's operations with the tool's rules over them.
fn playground<'a>(tool: &'a Tool, topic_type: &str, ops: &[Op]) -> Playground<'a> {
    let mut playground = Playground::new(tool, topic_type);
    for op in ops {
        playground.keep(op.clone());
    }
    playground
}

impl MockBackend {
    /// `me` is the id of the person editing; `tool` the draft as the version
    /// it would become.
    pub fn new(me: String, tool: Arc<Tool>) -> Self {
        MockBackend {
            me,
            blobs: HashMap::new(),
            tool,
            topics: Vec::new(),
            made: 0,
        }
    }

    /// Starts a topic as a copy of what the tool really has in it.
    pub fn copy_in(&mut self, topic: MockTopic, ops: Vec<Op>, members: Vec<Member>) {
        self.topics.push(Held {
            topic,
            copied: ops.len(),
            ops,
            members,
        });
    }

    fn fresh_hash(&mut self, what: &str) -> String {
        self.made += 1;
        let unique = format!("{what}:{}:{}:{}", self.me, self.made, now_micros());
        hex(blake3::hash(unique.as_bytes()))
    }

    fn position(&self, topic_id: &str) -> Result<usize, String> {
        let position = self
            .topics
            .iter()
            .position(|held| held.topic.id == topic_id);
        position.ok_or_else(|| format!("{topic_id} is not a topic this device is subscribed to"))
    }

    fn found(&self, topic_id: &str) -> Result<&Held, String> {
        Ok(&self.topics[self.position(topic_id)?])
    }

    fn held(&mut self, topic_id: &str) -> Result<&mut Held, String> {
        let position = self.position(topic_id)?;
        Ok(&mut self.topics[position])
    }

    fn is_private(&self, topic_type: &str) -> Result<bool, String> {
        self.tool
            .is_private(topic_type)
            .ok_or_else(|| format!("the tool has no topic type {topic_type}"))
    }

    /// The draft changed. With other rules, what was written here under the
    /// ones before is gone; the copied data stays.
    pub fn tool(&self) -> &Arc<Tool> {
        &self.tool
    }

    // A tool on show holds the operations it has read and is only ever told
    // of new ones: whoever calls this with other rules must load the tool
    // again, or it goes on showing what is gone.
    pub fn use_tool(&mut self, tool: Arc<Tool>) {
        if tool.rules_hash() != self.tool.rules_hash() {
            for held in &mut self.topics {
                held.ops.truncate(held.copied);
            }
        }
        self.tool = tool;
    }

    /// The topic's operations, one log per author, each oldest first.
    pub fn logs(&self, topic_id: &str) -> Result<Vec<Log>, String> {
        let mut logs: Vec<Log> = Vec::new();
        for op in &self.found(topic_id)?.ops {
            match logs.iter_mut().find(|log| log.author == op.author) {
                Some(log) => log.ops.push(op.clone()),
                None => logs.push(Log {
                    author: op.author.clone(),
                    ops: vec![op.clone()],
                }),
            }
        }
        Ok(logs)
    }

    /// One log of the topic, each operation with its position in it.
    fn log(&self, topic_id: &str, log_id: &str) -> Result<Vec<LoggedOp>, String> {
        let of_author = self.found(topic_id)?.ops.iter();
        let of_author = of_author.filter(|op| op.author == log_author(log_id));
        Ok(of_author
            .zip(0..)
            .map(|(op, position)| LoggedOp::at(position, op.clone()))
            .collect())
    }

    /// A blob the tool stored in the editor, and what it said it is.
    pub fn blob(&self, hash: &BlobHash) -> Option<(Vec<u8>, String)> {
        let blob = self.blobs.get(hash)?;
        Some((blob.bytes.clone(), blob.mime.clone()))
    }

    pub fn members(&self, topic_id: &str) -> Result<Vec<Member>, String> {
        Ok(self.found(topic_id)?.members.clone())
    }

    fn managed(&mut self, topic_id: &str) -> Result<&mut Held, String> {
        let me = self.me.clone();
        let held = self.held(topic_id)?;
        let manages = |member: &Member| member.member == me && member.access == "manage";
        if !held.members.iter().any(manages) {
            return Err("this device may not manage this private topic".to_string());
        }
        Ok(held)
    }
}

impl MockBackend {
    /// Answers a call the draft makes through the tool API.
    pub async fn answer(&mut self, call: Call) -> Result<Value, String> {
        let call = match call {
            Call::Store(call) => return self.answer_from_what_is_held(call).await,
            Call::Host(call) => call,
        };
        Ok(match call {
            HostCall::Me {} => json!(self.me().await?),
            HostCall::Topic { topic_type, key } => json!(self.topic(&topic_type, &key).await?),
            HostCall::StoreBlob {
                bytes,
                mime,
                options,
            } => {
                let topic = options.topic.map(|topic| topic.to_string());
                json!(self.store_blob(bytes.0, &mime, topic.as_deref()).await?)
            }
            HostCall::CreateOperation {
                topic_id,
                op_type,
                payload,
                options,
            } => {
                let topic = topic_id.to_string();
                let written = self.create_operation(&topic, &op_type, payload, options.blobs);
                json!(written.await?)
            }
            HostCall::SendEphemeral {
                topic_id,
                message_type,
                payload,
            } => {
                let topic = topic_id.to_string();
                json!(self.send_ephemeral(&topic, &message_type, payload).await?)
            }
            HostCall::CreateSpace { topic_type } => json!(self.create_space(&topic_type).await?),
            HostCall::JoinSpace {
                topic_type,
                topic_id,
            } => json!(self.join_space(&topic_type, &topic_id.to_string()).await?),
            HostCall::GetMembers { topic_id } => json!(self.members(&topic_id.to_string())?),
            HostCall::MyKeyBundle {} => json!(self.my_key_bundle().await?),
            HostCall::AddMember {
                topic_id,
                key_bundle,
                access,
            } => {
                let topic = topic_id.to_string();
                json!(self.add_member(&topic, &key_bundle, &access).await?)
            }
            HostCall::RemoveMember { topic_id, member } => {
                json!(self.remove_member(&topic_id.to_string(), &member).await?)
            }
        })
    }

    async fn answer_from_what_is_held(&mut self, call: StoreCall) -> Result<Value, String> {
        Ok(match call {
            StoreCall::ListTopics {} => json!(self.list_topics().await?),
            StoreCall::AllLogsForTopic { topic_id } => {
                json!(self.all_logs_for_topic(&topic_id.to_string()).await?)
            }
            StoreCall::GetLog {
                topic_id,
                log_id,
                start,
                end,
            } => json!(
                self.get_log(&topic_id.to_string(), &log_id, start, end)
                    .await?
            ),
            StoreCall::GetLogByTimestamp {
                topic_id,
                log_id,
                start_timestamp,
                end_timestamp,
            } => {
                let topic = topic_id.to_string();
                let log =
                    self.get_log_by_timestamp(&topic, &log_id, start_timestamp, end_timestamp);
                json!(log.await?)
            }
        })
    }

    async fn me(&mut self) -> Result<String, String> {
        Ok(self.me.clone())
    }

    async fn list_topics(&mut self) -> Result<Vec<MockTopic>, String> {
        Ok(self.topics.iter().map(|held| held.topic.clone()).collect())
    }

    async fn all_logs_for_topic(&mut self, topic: &str) -> Result<Vec<TopicLog>, String> {
        let logs = self.logs(topic)?;
        Ok(logs
            .iter()
            .map(|log| TopicLog::of_author(&log.author, log.ops.len() as u64))
            .collect())
    }

    async fn get_log(
        &mut self,
        topic: &str,
        log_id: &str,
        start: u64,
        end: u64,
    ) -> Result<Vec<LoggedOp>, String> {
        let mut log = self.log(topic, log_id)?;
        log.retain(|op| (start..end).contains(&op.position));
        Ok(log)
    }

    async fn get_log_by_timestamp(
        &mut self,
        topic: &str,
        log_id: &str,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, String> {
        let mut log = self.log(topic, log_id)?;
        log.retain(|logged| {
            let timestamp = logged.op.timestamp;
            start.is_none_or(|start| timestamp >= start) && end.is_none_or(|end| timestamp < end)
        });
        Ok(log)
    }

    /// It keeps its id while the editor is open, whatever the draft's rules
    /// become.
    async fn topic(&mut self, topic_type: &str, key: &str) -> Result<String, String> {
        if self.is_private(topic_type)? {
            return Err(format!(
                "topics of type {topic_type} are private: create one or join one"
            ));
        }
        let known = self
            .topics
            .iter()
            .find(|held| held.topic.topic_type == topic_type && held.topic.key == key);
        if let Some(held) = known {
            return Ok(held.topic.id.clone());
        }
        let id = self.tool.topic_id(topic_type, key);
        let topic = MockTopic {
            id: id.map_err(|error| error.to_string())?.to_string(),
            topic_type: topic_type.to_string(),
            key: key.to_string(),
        };
        let id = topic.id.clone();
        self.copy_in(topic, Vec::new(), Vec::new());
        Ok(id)
    }

    /// Nothing is encrypted here: a blob stored for a private topic is
    /// only remembered as such, so naming it is refused as the app would.
    async fn store_blob(
        &mut self,
        bytes: Vec<u8>,
        mime: &str,
        topic: Option<&str>,
    ) -> Result<BlobHash, String> {
        if bytes.len() > MAX_BLOB_BYTES {
            return Err(format!("a blob may weigh {MAX_BLOB_BYTES} bytes"));
        }
        let mut private_topic = None;
        if let Some(topic) = topic {
            let topic_type = &self.found(topic)?.topic.topic_type;
            if self.tool.is_private(topic_type) == Some(true) {
                private_topic = Some(topic.to_string());
            }
        }
        let hash = BlobHash::of(&bytes);
        let blob = MockBlob {
            bytes,
            mime: mime.to_string(),
            private_topic,
        };
        self.blobs.insert(hash, blob);
        Ok(hash)
    }

    /// As the person editing, by the draft's rules.
    async fn create_operation(
        &mut self,
        topic_id: &str,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<String, String> {
        if let Some(missing) = blobs.iter().find(|blob| !self.blobs.contains_key(blob)) {
            return Err(format!("the blob {missing} is not on this device"));
        }
        let stored_elsewhere = blobs
            .iter()
            .find(|blob| self.blobs[*blob].private_topic.as_deref() != Some(topic_id))
            .copied();
        let hash = self.fresh_hash("op");
        let (me, tool) = (self.me.clone(), self.tool.clone());
        let held = self.held(topic_id)?;
        let topic_type = held.topic.topic_type.clone();
        if tool.is_private(&topic_type) == Some(true) {
            let access = held.members.iter().find(|member| member.member == me);
            if access.is_none_or(|member| member.access == "read") {
                return Err("this device may not write in this private topic".to_string());
            }
            if let Some(stored_elsewhere) = stored_elsewhere {
                return Err(tool::api::not_stored_for_private_topic(&stored_elsewhere));
            }
        }
        let op = Op {
            hash: hash.clone(),
            author: me,
            timestamp: now_micros(),
            op_type: op_type.to_string(),
            payload,
            deps: Vec::new(),
            blobs,
            rules: tool.rules_hash().to_string(),
        };
        playground(&tool, &topic_type, &held.ops)
            .validate(&op)
            .map_err(|refusal| refusal.to_string())?;
        held.ops.push(op);
        Ok(hash)
    }

    /// Checked as the app would. There is nobody else here to receive it.
    async fn send_ephemeral(
        &mut self,
        topic_id: &str,
        message_type: &str,
        payload: Value,
    ) -> Result<(), String> {
        let topic_type = &self.found(topic_id)?.topic.topic_type;
        self.tool
            .validate_ephemeral(
                &self.tool.rules_hash().to_string(),
                topic_type,
                message_type,
                &payload,
            )
            .map_err(|refusal| refusal.to_string())?;
        if payload.to_string().len() > MAX_EPHEMERAL_BYTES {
            return Err(format!(
                "a short-lived message may weigh {MAX_EPHEMERAL_BYTES} bytes as JSON"
            ));
        }
        Ok(())
    }

    async fn create_space(&mut self, topic_type: &str) -> Result<String, String> {
        if !self.is_private(topic_type)? {
            return Err(format!("topics of type {topic_type} are not private"));
        }
        let topic = MockTopic {
            id: self.fresh_hash("space"),
            topic_type: topic_type.to_string(),
            key: String::new(),
        };
        let first = Member {
            member: self.me.clone(),
            access: "manage".to_string(),
        };
        let id = topic.id.clone();
        self.copy_in(topic, Vec::new(), vec![first]);
        Ok(id)
    }

    /// Here nobody is in it to add this device, so it stays empty.
    async fn join_space(&mut self, topic_type: &str, topic_id: &str) -> Result<String, String> {
        if !self.is_private(topic_type)? {
            return Err(format!("topics of type {topic_type} are not private"));
        }
        if self.found(topic_id).is_err() {
            let topic = MockTopic {
                id: topic_id.to_string(),
                topic_type: topic_type.to_string(),
                key: String::new(),
            };
            self.copy_in(topic, Vec::new(), Vec::new());
        }
        Ok(topic_id.to_string())
    }

    async fn my_key_bundle(&mut self) -> Result<String, String> {
        Ok(format!("{KEY_BUNDLE_PREFIX}{}", self.me))
    }

    /// Any text stands for a key bundle: its hash is the member's id.
    async fn add_member(
        &mut self,
        topic_id: &str,
        key_bundle: &str,
        access: &str,
    ) -> Result<String, String> {
        if !["read", "write", "manage"].contains(&access) {
            return Err(format!("{access} is not read, write or manage"));
        }
        let held = self.managed(topic_id)?;
        let member = match key_bundle.strip_prefix(KEY_BUNDLE_PREFIX) {
            Some(member) => member.to_string(),
            None => hex(blake3::hash(key_bundle.as_bytes())),
        };
        held.members.retain(|other| other.member != member);
        held.members.push(Member {
            member: member.clone(),
            access: access.to_string(),
        });
        Ok(member)
    }

    async fn remove_member(&mut self, topic_id: &str, member: &str) -> Result<(), String> {
        let held = self.managed(topic_id)?;
        held.members.retain(|other| other.member != member);
        Ok(())
    }
}

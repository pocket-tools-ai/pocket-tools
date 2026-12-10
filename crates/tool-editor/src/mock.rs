//! A stand-in for a tool's backend while it is edited: the tool on show in
//! the editor reads and writes here, in memory, instead of in its network.
//! It starts with a copy of the data the tool has on this device, and
//! judges what is written by the draft's rules, so new rules can be tried by
//! hand before anyone else gets them. Nothing written here leaves the
//! editor.

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use serde_json::{Value, json};
use tool::{GROUP_OP_TYPES, Op, Playground, Tool};

/// What a short-lived message may weigh as JSON, as in the app.
const MAX_EPHEMERAL_BYTES: usize = 4 * 1024;
const KEY_BUNDLE_PREFIX: &str = "mock-key-bundle:";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MockTopic {
    pub id: String,
    pub topic_type: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MockLog {
    pub author: String,
    pub ops: Vec<Op>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MockMember {
    pub member: String,
    pub access: String,
}

struct Held {
    topic: MockTopic,
    ops: Vec<Op>,
    /// How many of `ops`, the first ones, are copies of what the tool really
    /// has: those stay whatever the draft's rules become.
    copied: usize,
    /// Who is in it, if it is private.
    members: Vec<MockMember>,
}

pub struct MockBackend {
    me: String,
    /// The draft, compiled as the version it would become.
    tool: Arc<Tool>,
    topics: Vec<Held>,
    carried_over: Value,
    made: u64,
}

fn hex(hash: blake3::Hash) -> String {
    hash.to_hex().to_string()
}

fn now_micros() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_micros() as u64)
}

fn text<'a>(args: &'a [Value], index: usize, what: &str) -> Result<&'a str, String> {
    args.get(index)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{what} must be text"))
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
            tool,
            topics: Vec::new(),
            carried_over: json!([]),
            made: 0,
        }
    }

    /// What `carriedOver()` answers, if the tool is a clone that was offered
    /// something.
    pub fn offer(&mut self, carried_over: Value) {
        self.carried_over = carried_over;
    }

    /// Starts a topic as a copy of what the tool really has in it.
    pub fn copy_in(&mut self, topic: MockTopic, ops: Vec<Op>, members: Vec<MockMember>) {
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
    /// ones before is written again, in order, and what the new rules refuse
    /// is dropped; the copied data stays. Gives how many were dropped.
    pub fn use_tool(&mut self, tool: Arc<Tool>) -> usize {
        let same_rules = tool.rules_hash() == self.tool.rules_hash();
        self.tool = tool;
        if same_rules {
            return 0;
        }
        let rules = self.tool.rules_hash().to_string();
        let mut dropped = 0;
        for held in &mut self.topics {
            let written = held.ops.split_off(held.copied);
            if self.tool.is_private(&held.topic.topic_type).is_none() {
                dropped += written.len();
                continue;
            }
            let mut kept = playground(&self.tool, &held.topic.topic_type, &held.ops);
            for mut op in written {
                op.rules = rules.clone();
                match kept.validate(&op) {
                    Ok(()) => kept.keep(op),
                    Err(_) => dropped += 1,
                }
            }
            held.ops = kept.ops().to_vec();
        }
        dropped
    }

    /// The topic of this type and key. It keeps its id while the editor is
    /// open, whatever the draft's rules become.
    fn topic(&mut self, topic_type: &str, key: &str) -> Result<MockTopic, String> {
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
            return Ok(held.topic.clone());
        }
        let id = self.tool.topic_id(topic_type, key);
        let topic = MockTopic {
            id: id.map_err(|error| error.to_string())?.to_string(),
            topic_type: topic_type.to_string(),
            key: key.to_string(),
        };
        self.copy_in(topic.clone(), Vec::new(), Vec::new());
        Ok(topic)
    }

    fn topics(&self) -> Vec<MockTopic> {
        self.topics.iter().map(|held| held.topic.clone()).collect()
    }

    /// Writes an operation as the person editing, if the draft's rules
    /// accept it; gives its hash.
    fn create_operation(
        &mut self,
        topic_id: &str,
        op_type: &str,
        payload: Value,
    ) -> Result<String, String> {
        if GROUP_OP_TYPES.contains(&op_type) {
            return Err(format!("{op_type} is the app's to write"));
        }
        let hash = self.fresh_hash("op");
        let (me, tool) = (self.me.clone(), self.tool.clone());
        let held = self.held(topic_id)?;
        let topic_type = held.topic.topic_type.clone();
        if tool.is_private(&topic_type) == Some(true) {
            let access = held.members.iter().find(|member| member.member == me);
            if !access.is_some_and(|member| member.access != "read") {
                return Err("this device may not write in this private topic".to_string());
            }
        }
        let op = Op {
            hash: hash.clone(),
            author: me,
            timestamp: now_micros(),
            op_type: op_type.to_string(),
            payload,
            deps: Vec::new(),
            rules: tool.rules_hash().to_string(),
        };
        playground(&tool, &topic_type, &held.ops)
            .validate(&op)
            .map_err(|refusal| refusal.to_string())?;
        held.ops.push(op);
        Ok(hash)
    }

    /// The topic's operations, one log per author, each oldest first.
    pub fn logs(&self, topic_id: &str) -> Result<Vec<MockLog>, String> {
        let mut logs: Vec<MockLog> = Vec::new();
        for op in &self.found(topic_id)?.ops {
            match logs.iter_mut().find(|log| log.author == op.author) {
                Some(log) => log.ops.push(op.clone()),
                None => logs.push(MockLog {
                    author: op.author.clone(),
                    ops: vec![op.clone()],
                }),
            }
        }
        Ok(logs)
    }

    /// Checks a short-lived message as the app would. There is nobody else
    /// here to receive it.
    fn send_ephemeral(
        &self,
        topic_id: &str,
        message_type: &str,
        payload: &Value,
    ) -> Result<(), String> {
        let topic_type = &self.found(topic_id)?.topic.topic_type;
        self.tool
            .validate_ephemeral(self.tool.rules_hash(), topic_type, message_type, payload)
            .map_err(|refusal| refusal.to_string())?;
        if payload.to_string().len() > MAX_EPHEMERAL_BYTES {
            return Err(format!(
                "a short-lived message may weigh {MAX_EPHEMERAL_BYTES} bytes as JSON"
            ));
        }
        Ok(())
    }

    /// Starts a private topic with the person editing as its first member.
    fn create_space(&mut self, topic_type: &str) -> Result<MockTopic, String> {
        if !self.is_private(topic_type)? {
            return Err(format!("topics of type {topic_type} are not private"));
        }
        let topic = MockTopic {
            id: self.fresh_hash("space"),
            topic_type: topic_type.to_string(),
            key: String::new(),
        };
        let first = MockMember {
            member: self.me.clone(),
            access: "manage".to_string(),
        };
        self.copy_in(topic.clone(), Vec::new(), vec![first]);
        Ok(topic)
    }

    /// Subscribes to a private topic someone else would have started. Here
    /// nobody is in it to add this device, so it stays empty.
    fn join_space(&mut self, topic_type: &str, topic_id: &str) -> Result<MockTopic, String> {
        if !self.is_private(topic_type)? {
            return Err(format!("topics of type {topic_type} are not private"));
        }
        if let Ok(held) = self.found(topic_id) {
            return Ok(held.topic.clone());
        }
        let topic = MockTopic {
            id: topic_id.to_string(),
            topic_type: topic_type.to_string(),
            key: String::new(),
        };
        self.copy_in(topic.clone(), Vec::new(), Vec::new());
        Ok(topic)
    }

    pub fn members(&self, topic_id: &str) -> Result<Vec<MockMember>, String> {
        Ok(self.found(topic_id)?.members.clone())
    }

    fn managed(&mut self, topic_id: &str) -> Result<&mut Held, String> {
        let me = self.me.clone();
        let held = self.held(topic_id)?;
        let manages = |member: &MockMember| member.member == me && member.access == "manage";
        if !held.members.iter().any(manages) {
            return Err("this device may not manage this private topic".to_string());
        }
        Ok(held)
    }

    /// Adds whoever the key bundle stands for; gives their member id.
    fn add_member(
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
        held.members.push(MockMember {
            member: member.clone(),
            access: access.to_string(),
        });
        Ok(member)
    }

    fn remove_member(&mut self, topic_id: &str, member: &str) -> Result<(), String> {
        let held = self.managed(topic_id)?;
        held.members.retain(|other| other.member != member);
        Ok(())
    }

    /// Answers a call a tool makes through the tool API, as the app would:
    /// the same methods, taking and giving the same shapes.
    pub fn call(&mut self, method: &str, args: &[Value]) -> Result<Value, String> {
        let topic_id = |index: usize| text(args, index, "the topic's id");
        let topic_type = || text(args, 0, "the topic type");
        Ok(match method {
            "me" => json!(self.me),
            "listTopics" => json!(self.topics()),
            "topic" => {
                let key = args.get(1).and_then(Value::as_str).unwrap_or_default();
                json!(self.topic(topic_type()?, key)?.id)
            }
            "createOperation" => {
                let op_type = text(args, 1, "the operation type")?;
                let payload = args.get(2).cloned().unwrap_or(Value::Null);
                json!(self.create_operation(topic_id(0)?, op_type, payload)?)
            }
            "sendEphemeral" => {
                let message_type = text(args, 1, "the message type")?;
                let payload = args.get(2).unwrap_or(&Value::Null);
                self.send_ephemeral(topic_id(0)?, message_type, payload)?;
                Value::Null
            }
            "carriedOver" => self.carried_over.clone(),
            "createSpace" => json!(self.create_space(topic_type()?)?.id),
            "joinSpace" => json!(self.join_space(topic_type()?, topic_id(1)?)?.id),
            "myKeyBundle" => json!(format!("{KEY_BUNDLE_PREFIX}{}", self.me)),
            "addMember" => {
                let key_bundle = text(args, 1, "the key bundle")?;
                let access = args.get(2).and_then(Value::as_str).unwrap_or("write");
                json!(self.add_member(topic_id(0)?, key_bundle, access)?)
            }
            "removeMember" => {
                self.remove_member(topic_id(0)?, text(args, 1, "the member")?)?;
                Value::Null
            }
            _ => return Err(format!("The tool API has no method {method}")),
        })
    }

    /// Whether answering this call may have changed what `logs` or `members`
    /// answer for some topic.
    pub fn changes_data(method: &str) -> bool {
        matches!(method, "createOperation" | "addMember" | "removeMember")
    }
}

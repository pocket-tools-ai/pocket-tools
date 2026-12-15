//! The tool API: what a tool asks of the app from its sandbox
//! (`toolkit/api.js`), each call a method's name and its arguments as JSON.
//! The app answers from the tool's network; the tool editor from its
//! stand-in backend. Both answer through `call`, so the names, the arguments
//! and the shape of each answer are here and nowhere else.

use std::fmt::Display;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use base64::Engine;

use crate::{BlobHash, Op};

/// Everything one author published in a topic that the rules accepted,
/// oldest first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Log {
    pub author: String,
    pub ops: Vec<Op>,
}

/// One log of a topic, and how many valid operations it holds. An author
/// has one log in a topic today, and may come to have several: a log is
/// named by its id, never by its author.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicLog {
    pub log_id: String,
    pub author: String,
    pub length: u64,
}

impl TopicLog {
    pub fn of_author(author: &str, length: u64) -> Self {
        TopicLog {
            log_id: author.to_string(),
            author: author.to_string(),
            length,
        }
    }
}

/// Whose log it is. An author has one log in a topic for now, so the log's
/// id is the author's.
pub fn log_author(log_id: &str) -> &str {
    log_id
}

/// What a tool is told when a log has new operations: how long it is now.
/// The tool reads those it lacks with `getLog`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewOperations {
    pub topic_id: String,
    pub log_id: String,
    pub author: String,
    pub length: u64,
}

impl LoggedOp {
    pub fn at(position: u64, op: Op) -> Self {
        LoggedOp {
            log_id: op.author.to_string(),
            position,
            op,
        }
    }
}

/// An operation with where it sits: its log, and its position there, from 0.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggedOp {
    #[serde(flatten)]
    pub op: Op,
    pub log_id: String,
    pub position: u64,
}

/// Someone in a private topic, and what they may do there: "read", "write"
/// or "manage".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Member {
    pub member: String,
    pub access: String,
}

/// Why an operation in a private topic is refused when it names a blob that
/// was not encrypted for that topic.
pub fn not_stored_for_private_topic(blob: &BlobHash) -> String {
    format!(
        "the blob {blob} was not stored for this private topic: store it with storeBlob(bytes, mime, {{ topic }})"
    )
}

/// What answers a tool's calls. Topics are named by their ids as the tool
/// has them, as text.
// Only ever awaited on a backend whose type is known, so its futures are as
// `Send` as they are.
#[allow(async_fn_in_trait)]
pub trait ToolBackend {
    type Error: Display;
    /// `{ id, topicType, key }`.
    type Topic: Serialize;

    /// The person using the tool: the author of what they write, and their
    /// member id in private topics.
    async fn me(&mut self) -> Result<String, Self::Error>;

    /// Every topic this device is subscribed to.
    async fn list_topics(&mut self) -> Result<Vec<Self::Topic>, Self::Error>;

    /// Subscribes to the topic of this type and key, the same one on every
    /// device; gives its id.
    async fn topic(&mut self, topic_type: &str, key: &str) -> Result<String, Self::Error>;

    /// Every log of the topic, with its length.
    async fn all_logs_for_topic(&mut self, topic: &str) -> Result<Vec<TopicLog>, Self::Error>;

    /// The log's operations at positions `start` up to, not including, `end`.
    async fn get_log(
        &mut self,
        topic: &str,
        log_id: &str,
        start: u64,
        end: u64,
    ) -> Result<Vec<LoggedOp>, Self::Error>;

    /// The log's operations whose timestamp is `start` or later and before
    /// `end`, in the log's order. Without a bound, that side is open.
    async fn get_log_by_timestamp(
        &mut self,
        topic: &str,
        log_id: &str,
        start: Option<u64>,
        end: Option<u64>,
    ) -> Result<Vec<LoggedOp>, Self::Error>;

    /// Keeps bytes the tool stored, `mime` saying what they are; gives
    /// their hash, for an operation to name. `topic` is the topic of that
    /// operation, which a private one needs: the bytes are encrypted for it
    /// before they are kept, so the hash is that of what travels.
    async fn store_blob(
        &mut self,
        bytes: Vec<u8>,
        mime: &str,
        topic: Option<&str>,
    ) -> Result<BlobHash, Self::Error>;

    /// Writes an operation naming `blobs`, if the tool's rules accept it;
    /// gives its hash.
    async fn create_operation(
        &mut self,
        topic: &str,
        op_type: &str,
        payload: Value,
        blobs: Vec<BlobHash>,
    ) -> Result<String, Self::Error>;

    async fn send_ephemeral(
        &mut self,
        topic: &str,
        message_type: &str,
        payload: Value,
    ) -> Result<(), Self::Error>;

    /// Starts a private topic with this device as its first member; gives
    /// its id.
    async fn create_space(&mut self, topic_type: &str) -> Result<String, Self::Error>;

    /// Subscribes to a private topic someone else started; gives its id.
    async fn join_space(&mut self, topic_type: &str, topic: &str) -> Result<String, Self::Error>;

    /// Who is in the private topic now. Empty until this device is in it.
    async fn get_members(&mut self, topic: &str) -> Result<Vec<Member>, Self::Error>;

    /// What someone in a private topic needs to add this device.
    async fn my_key_bundle(&mut self) -> Result<String, Self::Error>;

    /// Adds whoever the key bundle stands for; gives their member id.
    async fn add_member(
        &mut self,
        topic: &str,
        key_bundle: &str,
        access: &str,
    ) -> Result<String, Self::Error>;

    async fn remove_member(&mut self, topic: &str, member: &str) -> Result<(), Self::Error>;
}

fn text<'a>(args: &'a [Value], index: usize, what: &str) -> Result<&'a str, String> {
    args.get(index)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{what} must be text"))
}

fn whole_number(args: &[Value], index: usize, what: &str) -> Result<u64, String> {
    args.get(index)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{what} must be a whole number"))
}

fn timestamp_if_given(args: &[Value], index: usize, what: &str) -> Result<Option<u64>, String> {
    match args.get(index) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => whole_number(args, index, what).map(Some),
    }
}

fn answer<T: Serialize, E: Display>(answered: Result<T, E>) -> Result<Value, String> {
    answered
        .map(|value| json!(value))
        .map_err(|error| error.to_string())
}

/// Answers a call a tool makes through the tool API from `backend`. A call
/// the API has not got, or with arguments it doesn't take, is refused here.
pub async fn call<B: ToolBackend>(
    backend: &mut B,
    method: &str,
    args: &[Value],
) -> Result<Value, String> {
    let topic = |index: usize| text(args, index, "the topic's id");
    let topic_type = || text(args, 0, "the topic type");
    let payload = || args.get(2).cloned().unwrap_or(Value::Null);
    match method {
        "me" => answer(backend.me().await),
        "listTopics" => answer(backend.list_topics().await),
        "topic" => {
            let key = args.get(1).and_then(Value::as_str).unwrap_or_default();
            answer(backend.topic(topic_type()?, key).await)
        }
        "allLogsForTopic" => answer(backend.all_logs_for_topic(topic(0)?).await),
        "getLog" => {
            let log_id = text(args, 1, "the log's id")?;
            let start = whole_number(args, 2, "the start")?;
            let end = whole_number(args, 3, "the end")?;
            answer(backend.get_log(topic(0)?, log_id, start, end).await)
        }
        "getLogByTimestamp" => {
            let log_id = text(args, 1, "the log's id")?;
            let start = timestamp_if_given(args, 2, "the start timestamp")?;
            let end = timestamp_if_given(args, 3, "the end timestamp")?;
            answer(
                backend
                    .get_log_by_timestamp(topic(0)?, log_id, start, end)
                    .await,
            )
        }
        "storeBlob" => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text(args, 0, "the blob, in base64,")?)
                .map_err(|_| "the blob must be in base64".to_string())?;
            let mime = args.get(1).and_then(Value::as_str).unwrap_or_default();
            let topic = args.get(2).and_then(|options| options.get("topic"));
            let topic = match topic {
                None | Some(Value::Null) => None,
                Some(Value::String(topic)) => Some(topic.as_str()),
                Some(_) => return Err("topic must be a topic's id".to_string()),
            };
            answer(backend.store_blob(bytes, mime, topic).await)
        }
        "createOperation" => {
            let op_type = text(args, 1, "the operation type")?;
            let blobs = match args.get(3).and_then(|options| options.get("blobs")) {
                None | Some(Value::Null) => Vec::new(),
                Some(blobs) => serde_json::from_value(blobs.clone())
                    .map_err(|_| "blobs must be a list of blob hashes".to_string())?,
            };
            answer(
                backend
                    .create_operation(topic(0)?, op_type, payload(), blobs)
                    .await,
            )
        }
        "sendEphemeral" => {
            let message_type = text(args, 1, "the message type")?;
            answer(
                backend
                    .send_ephemeral(topic(0)?, message_type, payload())
                    .await,
            )
        }
        "createSpace" => answer(backend.create_space(topic_type()?).await),
        "joinSpace" => answer(backend.join_space(topic_type()?, topic(1)?).await),
        "getMembers" => answer(backend.get_members(topic(0)?).await),
        "myKeyBundle" => answer(backend.my_key_bundle().await),
        "addMember" => {
            let key_bundle = text(args, 1, "the key bundle")?;
            let access = args.get(2).and_then(Value::as_str).unwrap_or("write");
            answer(backend.add_member(topic(0)?, key_bundle, access).await)
        }
        "removeMember" => {
            let member = text(args, 1, "the member")?;
            answer(backend.remove_member(topic(0)?, member).await)
        }
        _ => Err(format!("The tool API has no method {method}")),
    }
}

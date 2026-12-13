//! The tool API: what a tool asks of the app from its sandbox
//! (`toolkit/api.js`), each call a method's name and its arguments as JSON.
//! The app answers from the tool's network; the tool editor from its
//! stand-in backend. Both answer through `call`, so the names, the arguments
//! and the shape of each answer are here and nowhere else.

use std::fmt::Display;

use serde::Serialize;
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

/// Someone in a private topic, and what they may do there: "read", "write"
/// or "manage".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Member {
    pub member: String,
    pub access: String,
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

    /// Keeps bytes the tool stored, `mime` saying what they are; gives
    /// their hash, for an operation to name.
    async fn store_blob(&mut self, bytes: Vec<u8>, mime: &str) -> Result<BlobHash, Self::Error>;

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
        "storeBlob" => {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text(args, 0, "the blob, in base64,")?)
                .map_err(|_| "the blob must be in base64".to_string())?;
            let mime = args.get(1).and_then(Value::as_str).unwrap_or_default();
            answer(backend.store_blob(bytes, mime).await)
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

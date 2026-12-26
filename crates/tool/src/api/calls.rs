//! The tool API: what a tool asks from its sandbox (`toolkit/api.js`), each
//! call a method's name and its arguments as JSON, in the order the tool
//! gives them. Every call is described here and nowhere else.
//!
//! The tool's node answers a `NodeCall`, or a simulated backend in a tool
//! editor: a `StoreCall` from the tool's store, the same wherever the tool
//! runs, and a `HostCall` from its network. A `CallToOtherTools` takes
//! whoever has the person's other tools.

use std::fmt;

use base64::Engine;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::DeserializeOwned};
use serde_json::{Value, json};

use super::Access;
use crate::{Author, BlobHash, LogId, TopicId};

/// What the store answers alone: what this device has of the tool's topics.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StoreCall {
    /// `{ kind: "open", id, topicType, key }` or
    /// `{ kind: "space", id, topicType }` for every topic this device
    /// is subscribed to.
    ListTopics {},
    /// `{ logId, author, length }` for every log of the topic, whether
    /// this device syncs it right now or not.
    AllLogsForTopic { topic_id: TopicId },
    /// The log's operations at positions `start` up to, not including,
    /// `end`.
    GetLog {
        topic_id: TopicId,
        log_id: LogId,
        start: u64,
        end: u64,
    },
    /// The log's operations whose timestamp is `start_timestamp` or
    /// later and before `end_timestamp`, in the log's order. Without a
    /// bound, that side is open.
    GetLogByTimestamp {
        topic_id: TopicId,
        log_id: LogId,
        #[serde(default)]
        start_timestamp: Option<u64>,
        #[serde(default)]
        end_timestamp: Option<u64>,
    },
}

/// What takes whoever hosts the tool: someone to write as, a network to
/// reach, the members of a private topic, the bytes of a blob.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HostCall {
    /// The person using the tool: the author of what they write, and
    /// their member id in private topics.
    Me {},
    /// What the tool's manifest says: its name and its icon.
    Manifest {},
    /// Subscribes to the topic of this type and key, the same one on
    /// every device; gives its id.
    Topic {
        topic_type: String,
        #[serde(default)]
        key: String,
    },
    /// Keeps bytes the tool stored, `mime` saying what they are; gives
    /// their hash, for an operation to name.
    StoreBlob {
        bytes: Base64,
        mime: String,
        options: StoreBlobOptions,
    },
    /// Gives the bytes of a blob the tool shows, for the code of a function,
    /// which has no page to show it in.
    ReadBlob {
        hash: BlobHash,
    },
    /// Writes an operation, if the tool's rules accept it; gives its
    /// hash.
    CreateOperation {
        topic_id: TopicId,
        op_type: String,
        payload: Value,
        #[serde(default)]
        options: CreateOperationOptions,
    },
    SendEphemeral {
        topic_id: TopicId,
        message_type: String,
        payload: Value,
    },
    /// Starts a private topic with this device as its first member;
    /// gives its id.
    CreateSpace {
        topic_type: String,
    },
    /// Subscribes to a private topic someone else started; gives its id.
    JoinSpace {
        topic_type: String,
        topic_id: TopicId,
    },
    /// `{ member, access }` for everyone in the private topic now.
    /// Empty until this device is in it.
    GetMembers {
        topic_id: TopicId,
    },
    /// What someone in a private topic needs to add this device.
    MyKeyBundle {},
    /// Adds whoever the key bundle stands for; gives their member id.
    AddMember {
        topic_id: TopicId,
        key_bundle: String,
        access: Access,
    },
    RemoveMember {
        topic_id: TopicId,
        member: Author,
    },
}

/// What a tool calls on the person's other tools. No store or node answers
/// it: each is one tool's. Whoever has them all does.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallToOtherTools {
    /// Calls an external function of this tool on one of the person's
    /// other tools, and gives what it returns.
    CallOne { name: String, input: Value },
    /// Calls it on all of them, and gives a `CalledToolResult` for each.
    CallAll { name: String, input: Value },
}

/// What a tool calls on its own node.
#[derive(Clone, Debug, PartialEq)]
pub enum NodeCall {
    Store(StoreCall),
    Host(HostCall),
}

/// Any call a tool can make through the tool API.
#[derive(Clone, Debug, PartialEq)]
pub enum ApiCall {
    ToNode(NodeCall),
    ToOtherTools(CallToOtherTools),
}

impl ApiCall {
    /// The call as the tool made it. One the API has not got, or with
    /// arguments it doesn't take, is refused here.
    pub fn parse(method: &str, args: &[Value]) -> Result<ApiCall, String> {
        match method {
            "callOne" | "callAll" => read(method, args).map(ApiCall::ToOtherTools),
            "listTopics" | "allLogsForTopic" | "getLog" | "getLogByTimestamp" => {
                read(method, args).map(|call| ApiCall::ToNode(NodeCall::Store(call)))
            }
            _ => read(method, args).map(|call| ApiCall::ToNode(NodeCall::Host(call))),
        }
    }
}

impl CallToOtherTools {
    pub fn result_when_no_tool_answers(&self) -> Result<Value, String> {
        match self {
            CallToOtherTools::CallOne { .. } => Err("no other tool answers this".to_string()),
            CallToOtherTools::CallAll { .. } => Ok(json!([])),
        }
    }
}

fn read<C: DeserializeOwned>(method: &str, args: &[Value]) -> Result<C, String> {
    // From text, where serde_json takes a list for the fields of a call, in
    // their order; from a `Value` it doesn't.
    let call = json!({ method: args }).to_string();
    let mut deserializer = serde_json::Deserializer::from_str(&call);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let why = error.to_string();
        // Where in that text it is says nothing to whoever made the call.
        let why = why.rsplit_once(" at line ").map_or(&*why, |(why, _)| why);
        why.to_string()
    })
}

/// Bytes as they cross to and from the tool's sandbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base64(pub Vec<u8>);

impl fmt::Display for Base64 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&base64::engine::general_purpose::STANDARD.encode(&self.0))
    }
}

impl Serialize for Base64 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Base64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        base64::engine::general_purpose::STANDARD
            .decode(text)
            .map(Base64)
            .map_err(|_| serde::de::Error::custom("it is not base64"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StoreBlobOptions {
    /// The topic of the operation that will name the blob, which a private
    /// one needs: the bytes are encrypted for it before they are kept, so
    /// the hash is that of what travels.
    pub topic: Option<TopicId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CreateOperationOptions {
    /// The blobs the operation names.
    pub blobs: Vec<BlobHash>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOPIC: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

    fn joans_log() -> LogId {
        LogId::of_author(Author::fictional("joan"))
    }

    #[test]
    fn a_call_is_read_from_its_name_and_its_arguments_in_order() {
        let topic_id: TopicId = TOPIC.parse().unwrap();
        let args = [json!(TOPIC), json!(joans_log()), json!(2), json!(5)];
        let read = ApiCall::parse("getLog", &args);
        let expected = StoreCall::GetLog {
            topic_id,
            log_id: joans_log(),
            start: 2,
            end: 5,
        };
        assert_eq!(read, Ok(ApiCall::ToNode(NodeCall::Store(expected))));

        let written = ApiCall::parse(
            "createOperation",
            &[json!(TOPIC), json!("add-item"), Value::Null, json!({})],
        );
        let expected = HostCall::CreateOperation {
            topic_id,
            op_type: "add-item".to_string(),
            payload: Value::Null,
            options: CreateOperationOptions::default(),
        };
        assert_eq!(written, Ok(ApiCall::ToNode(NodeCall::Host(expected))));
        assert_eq!(
            ApiCall::parse("me", &[]),
            Ok(ApiCall::ToNode(NodeCall::Host(HostCall::Me {})))
        );
    }

    #[test]
    fn a_bound_left_out_is_open() {
        let open = ApiCall::parse("getLogByTimestamp", &[json!(TOPIC), json!(joans_log())]);
        let expected = StoreCall::GetLogByTimestamp {
            topic_id: TOPIC.parse().unwrap(),
            log_id: joans_log(),
            start_timestamp: None,
            end_timestamp: None,
        };
        assert_eq!(open, Ok(ApiCall::ToNode(NodeCall::Store(expected))));
    }

    #[test]
    fn a_refused_call_says_what_it_takes_and_which_argument_is_wrong() {
        let refused = |method: &str, args: &[Value]| ApiCall::parse(method, args).unwrap_err();
        let topic = json!(TOPIC);
        let log = json!(joans_log());

        assert_eq!(
            refused("getLog", &[topic.clone(), log.clone(), json!(0)]),
            "getLog: invalid length 3, expected struct variant StoreCall::GetLog with 4 elements"
        );
        assert_eq!(
            refused("getLog", &[topic.clone(), log, json!("0"), json!(1)]),
            "getLog[2]: invalid type: string \"0\", expected u64"
        );
        assert_eq!(
            refused("removeMember", &[topic.clone(), json!("joan")]),
            "removeMember[1]: \"joan\" is not 64 lowercase hex digits"
        );
        assert_eq!(
            refused("storeBlob", &[json!("not base64!"), json!(""), json!({})]),
            "storeBlob[0]: it is not base64"
        );
        let misnamed = [json!(""), json!(""), json!({ "topics": topic })];
        assert!(refused("storeBlob", &misnamed).contains("unknown field `topics`"));
        assert!(refused("fly", &[]).contains("`fly`"));
    }
}

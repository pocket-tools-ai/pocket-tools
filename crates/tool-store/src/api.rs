//! The tool API: what a tool asks from its sandbox (`toolkit/api.js`), each
//! call a method's name and its arguments as JSON, in the order the tool
//! gives them. Every call is described here and nowhere else: its name and
//! what it takes, which is all it takes to read one and to refuse one that
//! is malformed.
//!
//! What the store holds answers a `StoreCall` here, the same wherever the
//! tool runs. A `HostCall` takes whoever hosts the tool: its node answers
//! from its network, a tool editor's stand-in from memory.

use base64::Engine;
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::{Value, json};
use tool::{Author, BlobHash, LogId, TopicId, api::Access};

use crate::{StoreError, ToolStore};

/// One call's arguments as the tool gave them, taken in order.
struct Given<'a> {
    method: &'a str,
    takes: &'a [&'a str],
    args: std::slice::Iter<'a, Value>,
}

impl Given<'_> {
    /// As a tool writes the call: `getLog(topicId, logId, start, end)`.
    fn signature(&self) -> String {
        let takes: Vec<String> = self.takes.iter().map(|name| camel_case(name)).collect();
        format!("{}({})", self.method, takes.join(", "))
    }

    fn next<T: DeserializeOwned>(&mut self, name: &str) -> Result<T, String> {
        let given = self.args.next().cloned().unwrap_or(Value::Null);
        let left_out = given.is_null();
        T::deserialize(given).map_err(|mismatch| {
            let (signature, name) = (self.signature(), camel_case(name));
            if left_out {
                format!("{signature} needs {name}")
            } else {
                format!("{signature} can't take that {name}: {mismatch}")
            }
        })
    }
}

fn camel_case(snake_case: &str) -> String {
    let mut words = snake_case.split('_');
    let mut camel = words.next().unwrap_or_default().to_string();
    for word in words {
        let (first, rest) = word.split_at(word.len().min(1));
        camel.push_str(&first.to_uppercase());
        camel.push_str(rest);
    }
    camel
}

/// The calls of one kind: each a method's name as the tool says it, and
/// what it takes, in order. A value the tool leaves out arrives as `null`,
/// which only an `Option` or any JSON takes.
macro_rules! calls {
    (
        $(#[$about:meta])*
        $kind:ident {
            $($(#[$doc:meta])* $method:literal => $call:ident($($takes:ident: $type:ty),*),)*
        }
    ) => {
        $(#[$about])*
        #[derive(Clone, Debug, PartialEq)]
        pub enum $kind {
            $($(#[$doc])* $call { $($takes: $type),* },)*
        }

        impl $kind {
            /// Nothing for a method that is not of this kind.
            pub fn parse(method: &str, args: &[Value]) -> Option<Result<Self, String>> {
                match method {
                    $($method => {
                        #[allow(unused_mut, unused_variables)]
                        fn read(mut given: Given) -> Result<$kind, String> {
                            Ok($kind::$call { $($takes: given.next(stringify!($takes))?),* })
                        }
                        Some(read(Given {
                            method,
                            takes: &[$(stringify!($takes)),*],
                            args: args.iter(),
                        }))
                    })*
                    _ => None,
                }
            }
        }
    };
}

calls! {
    /// What the store answers alone: what this device has of the tool's
    /// topics.
    StoreCall {
        /// `{ kind: "open", id, topicType, key }` or
        /// `{ kind: "space", id, topicType }` for every topic this device
        /// is subscribed to.
        "listTopics" => ListTopics(),
        /// `{ logId, author, length }` for every log of the topic, whether
        /// this device syncs it right now or not.
        "allLogsForTopic" => AllLogsForTopic(topic_id: TopicId),
        /// The log's operations at positions `start` up to, not including,
        /// `end`.
        "getLog" => GetLog(topic_id: TopicId, log_id: LogId, start: u64, end: u64),
        /// The log's operations whose timestamp is `start_timestamp` or
        /// later and before `end_timestamp`, in the log's order. Without a
        /// bound, that side is open.
        "getLogByTimestamp" => GetLogByTimestamp(
            topic_id: TopicId,
            log_id: LogId,
            start_timestamp: Option<u64>,
            end_timestamp: Option<u64>
        ),
    }
}

calls! {
    /// What takes whoever hosts the tool: someone to write as, a network to
    /// reach, the members of a private topic, the bytes of a blob.
    HostCall {
        /// The person using the tool: the author of what they write, and
        /// their member id in private topics.
        "me" => Me(),
        /// What the tool's manifest says: its name and its icon.
        "manifest" => Manifest(),
        /// Subscribes to the topic of this type and key, the same one on
        /// every device; gives its id.
        "topic" => Topic(topic_type: String, key: String),
        /// Keeps bytes the tool stored, `mime` saying what they are; gives
        /// their hash, for an operation to name.
        "storeBlob" => StoreBlob(bytes: Base64, mime: String, options: StoreBlobOptions),
        /// Writes an operation, if the tool's rules accept it; gives its
        /// hash.
        "createOperation" => CreateOperation(
            topic_id: TopicId,
            op_type: String,
            payload: Value,
            options: CreateOperationOptions
        ),
        "sendEphemeral" => SendEphemeral(topic_id: TopicId, message_type: String, payload: Value),
        /// Starts a private topic with this device as its first member;
        /// gives its id.
        "createSpace" => CreateSpace(topic_type: String),
        /// Subscribes to a private topic someone else started; gives its id.
        "joinSpace" => JoinSpace(topic_type: String, topic_id: TopicId),
        /// `{ member, access }` for everyone in the private topic now.
        /// Empty until this device is in it.
        "getMembers" => GetMembers(topic_id: TopicId),
        /// What someone in a private topic needs to add this device.
        "myKeyBundle" => MyKeyBundle(),
        /// Adds whoever the key bundle stands for; gives their member id.
        "addMember" => AddMember(topic_id: TopicId, key_bundle: String, access: Access),
        "removeMember" => RemoveMember(topic_id: TopicId, member: Author),
    }
}

calls! {
    /// What a tool calls on the person's other tools. No store or node
    /// answers it: each is one tool's. Whoever has them all does.
    OtherToolsCall {
        /// Calls a definition this tool consumes on one of the person's
        /// other tools: `{ tool, output }`.
        "callOne" => CallOne(name: String, input: Value),
        /// Calls it on all of them: `{ tool, output }[]`, with `error` in place of
        /// `output` for one that failed.
        "callAll" => CallAll(name: String, input: Value),
    }
}

impl OtherToolsCall {
    /// What the tool hears where there are no others.
    pub fn answered_by_nobody(&self) -> Result<Value, String> {
        match self {
            OtherToolsCall::CallOne { .. } => Err("no other tool answers this".to_string()),
            OtherToolsCall::CallAll { .. } => Ok(json!([])),
        }
    }
}

/// Bytes as they cross from the tool's sandbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Base64(pub Vec<u8>);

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

/// A call a tool makes through the tool API for something of its own.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Store(StoreCall),
    Host(HostCall),
}

impl Call {
    /// The call as the tool made it. One the API has not got, or with
    /// arguments it doesn't take, is refused here.
    pub fn parse(method: &str, args: &[Value]) -> Result<Call, String> {
        if let Some(call) = StoreCall::parse(method, args) {
            return call.map(Call::Store);
        }
        match HostCall::parse(method, args) {
            Some(call) => call.map(Call::Host),
            None => Err(format!("The tool API has no method {method}")),
        }
    }
}

impl ToolStore {
    pub fn answer(&self, call: StoreCall) -> Result<Value, StoreError> {
        let logs = &self.logs;
        Ok(match call {
            StoreCall::ListTopics {} => json!(self.topics.subscribed()?),
            StoreCall::AllLogsForTopic { topic_id } => {
                json!(logs.all_logs_for_topic(&topic_id)?)
            }
            StoreCall::GetLog {
                topic_id,
                log_id,
                start,
                end,
            } => json!(logs.get_log(&topic_id, &log_id, start, end)?),
            StoreCall::GetLogByTimestamp {
                topic_id,
                log_id,
                start_timestamp,
                end_timestamp,
            } => json!(logs.get_log_by_timestamp(
                &topic_id,
                &log_id,
                start_timestamp,
                end_timestamp
            )?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOPIC: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

    fn joans_log() -> LogId {
        LogId::of_author(Author::stand_in("joan"))
    }

    #[test]
    fn a_call_is_read_from_its_name_and_its_arguments_in_order() {
        let topic_id: TopicId = TOPIC.parse().unwrap();
        let args = [json!(TOPIC), json!(joans_log()), json!(2), json!(5)];
        let read = Call::parse("getLog", &args);
        let expected = StoreCall::GetLog {
            topic_id,
            log_id: joans_log(),
            start: 2,
            end: 5,
        };
        assert_eq!(read, Ok(Call::Store(expected)));

        let written = Call::parse(
            "createOperation",
            &[json!(TOPIC), json!("add-item"), Value::Null, json!({})],
        );
        let expected = HostCall::CreateOperation {
            topic_id,
            op_type: "add-item".to_string(),
            payload: Value::Null,
            options: CreateOperationOptions::default(),
        };
        assert_eq!(written, Ok(Call::Host(expected)));
        assert_eq!(Call::parse("me", &[]), Ok(Call::Host(HostCall::Me {})));
    }

    #[test]
    fn a_bound_left_out_is_open() {
        let open = Call::parse("getLogByTimestamp", &[json!(TOPIC), json!(joans_log())]);
        let expected = StoreCall::GetLogByTimestamp {
            topic_id: TOPIC.parse().unwrap(),
            log_id: joans_log(),
            start_timestamp: None,
            end_timestamp: None,
        };
        assert_eq!(open, Ok(Call::Store(expected)));
    }

    #[test]
    fn a_refused_call_says_what_it_takes_and_which_argument_is_wrong() {
        let refused = |method: &str, args: &[Value]| Call::parse(method, args).unwrap_err();

        assert_eq!(
            refused("getLog", &[json!(TOPIC), json!(joans_log()), json!(0)]),
            "getLog(topicId, logId, start, end) needs end"
        );
        assert_eq!(
            refused(
                "getLog",
                &[json!(TOPIC), json!(joans_log()), json!("0"), json!(1)]
            ),
            "getLog(topicId, logId, start, end) can't take that start: invalid type: string \"0\", expected u64"
        );
        assert_eq!(
            refused("getLog", &[json!(TOPIC), json!("joan"), json!(0), json!(1)]),
            "getLog(topicId, logId, start, end) can't take that logId: \"joan\" is not 64 lowercase hex digits"
        );
        assert_eq!(
            refused("removeMember", &[json!(TOPIC), json!("joan")]),
            "removeMember(topicId, member) can't take that member: \"joan\" is not 64 lowercase hex digits"
        );
        assert_eq!(
            refused("addMember", &[json!(TOPIC), json!("joan"), json!("pull")]),
            "addMember(topicId, keyBundle, access) can't take that access: unknown variant `pull`, expected one of `read`, `write`, `manage`"
        );
        assert_eq!(
            refused("allLogsForTopic", &[json!("items")]),
            "allLogsForTopic(topicId) can't take that topicId: \"items\" is not 64 lowercase hex digits"
        );
        assert_eq!(
            refused("storeBlob", &[json!("not base64!"), json!(""), json!({})]),
            "storeBlob(bytes, mime, options) can't take that bytes: it is not base64"
        );
        let misnamed = [json!(""), json!(""), json!({ "topics": TOPIC })];
        assert!(refused("storeBlob", &misnamed).contains("unknown field `topics`"));
        assert_eq!(refused("fly", &[]), "The tool API has no method fly");
    }
}

//! What `toolkit/api.js` can ask: a variant is a method, and its fields are
//! the method's arguments, in order.

use std::fmt;

use base64::Engine;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::DeserializeOwned};
use serde_json::{Value, json};

use super::Access;
use crate::{Author, BlobHash, LogId, ToolId, TopicId};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StoreCall {
    /// Those this device is subscribed to.
    ListTopics {},
    /// Also those this device does not sync right now.
    AllLogsForTopic { topic_id: TopicId },
    /// Up to `end`, not including it.
    GetLog {
        topic_id: TopicId,
        log_id: LogId,
        start: u64,
        end: u64,
    },
    /// Up to `end_timestamp`, not including it.
    GetLogByTimestamp {
        topic_id: TopicId,
        log_id: LogId,
        #[serde(default)]
        start_timestamp: Option<u64>,
        #[serde(default)]
        end_timestamp: Option<u64>,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HostCall {
    Me {},
    Manifest {},
    /// Subscribes to the topic and gives its id.
    Topic {
        topic_type: String,
        #[serde(default, deserialize_with = "default_if_null")]
        key: String,
    },
    StoreBlob {
        bytes: Base64,
        mime: String,
        options: StoreBlobOptions,
    },
    /// For a query or a mutation, which have no page to show a blob in.
    ReadBlob {
        hash: BlobHash,
    },
    CreateOperation {
        topic_id: TopicId,
        op_type: String,
        payload: Value,
        #[serde(default, deserialize_with = "default_if_null")]
        options: CreateOperationOptions,
    },
    SendEphemeral {
        topic_id: TopicId,
        message_type: String,
        payload: Value,
    },
    CreateGroup {
        topic_type: String,
        options: CreateGroupOptions,
    },
    /// Whoever joins need not say whether it is private: the group does.
    JoinGroup {
        topic_type: String,
        topic_id: TopicId,
    },
    /// Of a private group, empty until this device is in it.
    GetMembers {
        topic_id: TopicId,
    },
    MyKeyBundle {},
    AddMember {
        topic_id: TopicId,
        /// Their id, or their key bundle, which a private group needs.
        member: String,
        #[serde(default, deserialize_with = "default_if_null")]
        access: Access,
    },
    RemoveMember {
        topic_id: TopicId,
        member: Author,
    },
}

/// What a page that makes one of these calls is told.
pub const ONLY_OWN_CODE_CALLS_OTHER_TOOLS: &str =
    "only a query or a mutation calls other tools, not the page";

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CallToOtherTools {
    QueryTool {
        name: String,
        #[serde(default = "nothing_given", deserialize_with = "nothing_given_if_null")]
        input: Value,
        #[serde(default, deserialize_with = "default_if_null")]
        options: OneToolOptions,
    },
    QueryTools {
        name: String,
        #[serde(default = "nothing_given", deserialize_with = "nothing_given_if_null")]
        input: Value,
    },
    MutateTool {
        name: String,
        #[serde(default = "nothing_given", deserialize_with = "nothing_given_if_null")]
        input: Value,
        #[serde(default, deserialize_with = "default_if_null")]
        options: OneToolOptions,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OneToolOptions {
    /// The only one that may answer.
    pub tool: Option<ToolId>,
}

/// Any at all: whether it may go where it says is not looked at here.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HttpRequest {
    pub url: String,
    pub method: String,
    /// In order, and a name may come more than once.
    pub headers: Vec<(String, String)>,
    pub body: Option<Base64>,
}

fn read_http_request(args: &[Value]) -> Result<HttpRequest, String> {
    let request = args.first().cloned().unwrap_or_default();
    serde_json::from_value(request).map_err(|error| format!("httpRequest: {error}"))
}

/// Whether the tool may show it is not looked at here.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExternalPageCall {
    /// Gives the id of the page of the app's that shows it.
    OpenExternalPage { url: String },
}

/// Runs code of the tool's own.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OwnCodeCall {
    Query {
        name: String,
        #[serde(default = "nothing_given", deserialize_with = "nothing_given_if_null")]
        input: Value,
        /// The page follows it under this name: it is told when what it read in
        /// other tools changes, until it says `unfollowQuery`.
        #[serde(default)]
        followed_as: Option<String>,
    },
    UnfollowQuery {
        followed_as: String,
    },
    Mutate {
        name: String,
        #[serde(default = "nothing_given", deserialize_with = "nothing_given_if_null")]
        input: Value,
        /// In the input, `{ "$file": n }` stands for the one at `n`.
        files: Vec<InputFile>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputFile {
    pub bytes: Base64,
    pub mime: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NodeCall {
    Store(StoreCall),
    Host(HostCall),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ApiCall {
    ToNode(NodeCall),
    ToOwnCode(OwnCodeCall),
    ToOtherTools(CallToOtherTools),
    HttpRequest(HttpRequest),
    ExternalPage(ExternalPageCall),
    /// Which tool this one is a clone of.
    ClonedFrom,
}

/// What a page asks for itself. All else is for the code of its queries and its
/// mutations.
const METHODS_OF_A_PAGE: [&str; 8] = [
    "query",
    "unfollowQuery",
    "mutate",
    "sendEphemeral",
    "manifest",
    "clonedFrom",
    "httpRequest",
    "openExternalPage",
];

impl ApiCall {
    pub fn parse_from_page(method: &str, args: &[Value]) -> Result<ApiCall, String> {
        if !METHODS_OF_A_PAGE.contains(&method) {
            return Err(format!(
                "a page can't call {method}: it is for the code of a query or a mutation"
            ));
        }
        ApiCall::parse(method, args)
    }

    pub fn parse(method: &str, args: &[Value]) -> Result<ApiCall, String> {
        match method {
            "query" | "unfollowQuery" | "mutate" => read(method, args).map(ApiCall::ToOwnCode),
            "queryTool" | "queryTools" | "mutateTool" => {
                read(method, args).map(ApiCall::ToOtherTools)
            }
            "httpRequest" => read_http_request(args).map(ApiCall::HttpRequest),
            "openExternalPage" => read(method, args).map(ApiCall::ExternalPage),
            "clonedFrom" => Ok(ApiCall::ClonedFrom),
            "listTopics" | "allLogsForTopic" | "getLog" | "getLogByTimestamp" => {
                read(method, args).map(|call| ApiCall::ToNode(NodeCall::Store(call)))
            }
            _ => read(method, args).map(|call| ApiCall::ToNode(NodeCall::Host(call))),
        }
    }
}

impl CallToOtherTools {
    pub fn input(&self) -> &Value {
        match self {
            CallToOtherTools::QueryTool { input, .. }
            | CallToOtherTools::QueryTools { input, .. }
            | CallToOtherTools::MutateTool { input, .. } => input,
        }
    }

    pub fn result_when_no_tool_answers(&self) -> Result<Value, String> {
        match self {
            CallToOtherTools::QueryTool { .. } | CallToOtherTools::MutateTool { .. } => {
                Err("no other tool answers this".to_string())
            }
            CallToOtherTools::QueryTools { .. } => Ok(json!([])),
        }
    }
}

fn read<C: DeserializeOwned>(method: &str, args: &[Value]) -> Result<C, String> {
    // From text: from a `Value`, serde_json takes no list for a call's fields.
    let call = json!({ method: args }).to_string();
    let mut deserializer = serde_json::Deserializer::from_str(&call);
    serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        let why = error.to_string();
        // The position is in that text, which the caller never sees.
        let why = why.rsplit_once(" at line ").map_or(&*why, |(why, _)| why);
        why.to_string()
    })
}

fn nothing_given() -> Value {
    json!({})
}

fn nothing_given_if_null<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Value, D::Error> {
    Ok(Option::deserialize(deserializer)?.unwrap_or_else(nothing_given))
}

/// The code of a tool gives null where it gives `undefined`.
fn default_if_null<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    deserializer: D,
) -> Result<T, D::Error> {
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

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
    /// A private group must be given: the bytes are encrypted for it first,
    /// and the hash is of the encrypted bytes.
    pub topic: Option<TopicId>,
}

/// It has no default, so nobody writes for everyone to read without saying so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateGroupOptions {
    pub private: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CreateOperationOptions {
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
    fn a_page_reads_and_writes_only_through_its_own_code() {
        let args = [json!("list"), json!({})];
        assert!(ApiCall::parse_from_page("query", &args).is_ok());
        for method in ["topic", "createOperation", "queryTool", "me"] {
            let refused = ApiCall::parse_from_page(method, &args).unwrap_err();
            assert!(refused.contains("query or a mutation"), "{refused}");
        }
    }

    #[test]
    fn one_tool_alone_can_be_called() {
        let original = ToolId::of(b"original");
        let called = |options: &[Value]| {
            let args = [&[json!("items"), json!({})], options].concat();
            match ApiCall::parse("queryTool", &args) {
                Ok(ApiCall::ToOtherTools(CallToOtherTools::QueryTool { options, .. })) => {
                    options.tool
                }
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(called(&[]), None);
        assert_eq!(called(&[json!({})]), None);
        assert_eq!(called(&[Value::Null]), None);
        assert_eq!(called(&[json!({ "tool": original })]), Some(original));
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

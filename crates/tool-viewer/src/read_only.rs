//! What someone without the app may ask of a tool: everything that reads,
//! nothing that writes. The tool asks as it does in the app; what it may
//! not do is answered with `NeedsApp`, for the page around it to offer the
//! app, and only then is the call refused.

use serde_json::{Value, json};
use tool::api::{HostCall, NodeCall};

/// What the tool hears when a call it made needed the app.
pub const NEEDS_THE_APP: &str = "This needs the Eines de Butxaca app";

#[derive(Debug, PartialEq)]
pub enum ReadOnlyAnswer {
    /// The node answers it, as it would in the app.
    Ask(NodeCall),
    /// Answered as it is for nobody in particular.
    Answer(Value),
    /// It would write: only the app can.
    NeedsApp,
}

/// How the viewer takes a call.
pub fn decide_for_viewer(call: NodeCall) -> ReadOnlyAnswer {
    let host = match call {
        NodeCall::Store(_) => return ReadOnlyAnswer::Ask(call),
        NodeCall::Host(host) => host,
    };
    match host {
        // Subscribing to a topic in the open only reads it: a private type
        // is refused by the store.
        HostCall::Topic { .. } | HostCall::Manifest {} => ReadOnlyAnswer::Ask(NodeCall::Host(host)),
        // Whoever looks is nobody the tool knows, and in no private topic.
        HostCall::Me {} => ReadOnlyAnswer::Answer(Value::Null),
        HostCall::GetMembers { .. } => ReadOnlyAnswer::Answer(json!([])),
        // Its key bundle would let someone add the viewer to a private
        // topic, whose data it would then show to anyone.
        HostCall::MyKeyBundle {}
        | HostCall::StoreBlob { .. }
        | HostCall::ReadBlob { .. }
        | HostCall::CreateOperation { .. }
        | HostCall::SendEphemeral { .. }
        | HostCall::CreateSpace { .. }
        | HostCall::JoinSpace { .. }
        | HostCall::AddMember { .. }
        | HostCall::RemoveMember { .. } => ReadOnlyAnswer::NeedsApp,
    }
}

#[cfg(test)]
mod tests {
    use tool::api::ApiCall;

    use super::*;

    const TOPIC: &str = "00000000000000000000000000000000000000000000000000000000000000aa";
    const MEMBER: &str = "00000000000000000000000000000000000000000000000000000000000000bb";

    fn taken(method: &str, args: &[Value]) -> ReadOnlyAnswer {
        match ApiCall::parse(method, args) {
            Ok(ApiCall::ToNode(call)) => decide_for_viewer(call),
            other => panic!("{method} is not for the node: {other:?}"),
        }
    }

    #[test]
    fn whatever_reads_is_answered() {
        for (method, args) in [
            ("listTopics", vec![]),
            ("allLogsForTopic", vec![json!(TOPIC)]),
            (
                "getLog",
                vec![json!(TOPIC), json!(MEMBER), json!(0), json!(1)],
            ),
            ("getLogByTimestamp", vec![json!(TOPIC), json!(MEMBER)]),
            ("topic", vec![json!("items"), json!("")]),
        ] {
            assert!(
                matches!(taken(method, &args), ReadOnlyAnswer::Ask(_)),
                "{method}"
            );
        }
        assert_eq!(taken("me", &[]), ReadOnlyAnswer::Answer(Value::Null));
        assert_eq!(
            taken("getMembers", &[json!(TOPIC)]),
            ReadOnlyAnswer::Answer(json!([]))
        );
    }

    #[test]
    fn whatever_writes_needs_the_app() {
        for (method, args) in [
            (
                "createOperation",
                vec![json!(TOPIC), json!("add-item"), json!({}), json!({})],
            ),
            (
                "sendEphemeral",
                vec![json!(TOPIC), json!("typing"), json!({})],
            ),
            ("storeBlob", vec![json!(""), json!(""), json!({})]),
            ("createSpace", vec![json!("chat")]),
            ("joinSpace", vec![json!("chat"), json!(TOPIC)]),
            ("myKeyBundle", vec![]),
            (
                "addMember",
                vec![json!(TOPIC), json!("bundle"), json!("write")],
            ),
            ("removeMember", vec![json!(TOPIC), json!(MEMBER)]),
        ] {
            assert_eq!(taken(method, &args), ReadOnlyAnswer::NeedsApp, "{method}");
        }
    }
}

// Each test file uses a different part of these.
#![allow(dead_code)]

use std::{collections::BTreeMap, sync::Arc};

use tool::{Author, GenesisNonce, Op, OpHash, RulesHash, Tool, ToolBundle, TopicId, WrittenOp};
use tool_store::{ReceivedOp, ReceivedVersionOp, ToolStore, VersionOp};

/// Whoever goes by this name in a test.
pub fn author(name: &str) -> Author {
    Author::stand_in(name)
}

/// The operation a test calls by this name.
pub fn op_hash(name: &str) -> OpHash {
    OpHash::of(name.as_bytes())
}

/// The log a test's author by this name has in a topic.
pub fn log_id(name: &str) -> tool::LogId {
    tool::LogId::of_author(author(name))
}

/// Who owns the tools of these fixtures, when nobody in particular does.
pub fn the_tools_author() -> Author {
    author("the tool's author")
}

/// The hash of the shopping list's rules, which its fixture operations are
/// written under.
pub fn list_rules() -> RulesHash {
    static RULES: std::sync::LazyLock<RulesHash> =
        std::sync::LazyLock::new(|| list_tool("").rules_hash());
    *RULES
}

fn authored_by(author: Author, files: BTreeMap<String, Vec<u8>>) -> Tool {
    ToolBundle::new(files)
        .unwrap()
        .made_by(author, GenesisNonce::from([0; 16]))
        .compile()
        .unwrap()
}

/// Publishes the version these fixtures' operations are written under, as
/// the author's device does when the tool is created.
pub fn released(store: ToolStore) -> ToolStore {
    let tool = store.tool();
    let version = ReceivedVersionOp {
        hash: op_hash("version-1"),
        author: tool.genesis().author,
        seq: 0,
        timestamp: 0,
        op: VersionOp::Version {
            bundle: tool.bundle().hash(),
            parts: tool.parts(),
            accepts: None,
        },
    };
    store.receive_version(&version).unwrap();
    store
}

const VALIDATE_REMOVE: &str = "export function validate(op, ctx) {
    return ctx.get(op.payload.item).type === 'add-item';
}";

const NOTIFY_REMOVE: &str = "export function notify(op, ctx) {
    return { title: 'Compra', body: 'Fora: ' + ctx.get(op.payload.item).payload.text, route: '/' };
}";

/// A shopping list, with private lists too; `style` only changes how it looks.
pub fn list_tool(style: &str) -> Arc<Tool> {
    list_tool_of(the_tools_author(), style)
}

/// The same list, made by `author`.
pub fn list_tool_of(author: Author, style: &str) -> Arc<Tool> {
    let files = [
        (
            "view/ui/manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("view/ui/icon.svg", "<svg/>"),
        ("view/ui/style.css", style),
        ("rules/topics/items/topic.json", r#"{ "private": false }"#),
        (
            "rules/topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        (
            "rules/topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
        (
            "rules/topics/items/ops/remove-item/schema.json",
            r#"{ "type": "object", "required": ["item"] }"#,
        ),
        (
            "rules/topics/items/ops/remove-item/validate.js",
            VALIDATE_REMOVE,
        ),
        ("view/notifications/items/remove-item.js", NOTIFY_REMOVE),
        (
            "rules/topics/items/ephemeral/typing/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        ("rules/topics/secrets/topic.json", r#"{ "private": true }"#),
        (
            "rules/topics/secrets/ephemeral/typing/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        (
            "rules/topics/secrets/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        (
            "rules/topics/secrets/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
    ];
    let files: BTreeMap<String, Vec<u8>> = files
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    Arc::new(authored_by(author, files))
}

/// What whoever goes by `by` published at `seq` in their log, as it arrives
/// from them: the operation tests call `{by}-{seq}`.
pub fn published(by: &str, seq: u64, op_type: &str, payload: serde_json::Value) -> ReceivedOp {
    ReceivedOp {
        seq,
        op: Op {
            hash: op_hash(&format!("{by}-{seq}")),
            timestamp: seq,
            written: WrittenOp {
                author: author(by),
                op_type: op_type.to_string(),
                payload,
                blobs: Vec::new(),
                rules: list_rules(),
            },
        },
    }
}

#[derive(Debug, PartialEq)]
pub struct Log {
    pub author: Author,
    pub ops: Vec<Op>,
}

/// Every author's whole log in the topic, read as a tool reads it.
pub fn whole_logs(store: &ToolStore, topic: &TopicId) -> Vec<Log> {
    store
        .logs
        .all_logs_for_topic(topic)
        .unwrap()
        .into_iter()
        .map(|log| Log {
            author: log.author,
            ops: store
                .logs
                .get_log(topic, &log.log_id, 0, log.length)
                .unwrap()
                .into_iter()
                .map(|logged| logged.op)
                .collect(),
        })
        .collect()
}

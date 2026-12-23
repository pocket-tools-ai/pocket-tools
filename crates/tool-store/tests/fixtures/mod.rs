// Each test file uses a different part of these.
#![allow(dead_code)]

use std::sync::Arc;

use tool::{
    Author, GenesisNonce, Op, OpHash, RulesHash, Tool, TopicId, WrittenOp, testing::TestTool,
};
use tool_store::{Branch, ReceivedOp, ReceivedVersionOp, ToolStore, Version, VersionOp};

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

fn authored_by(author: Author, files: TestTool) -> Tool {
    files
        .bundle()
        .made_by(author, GenesisNonce::from([0; 16]))
        .compile()
        .unwrap()
}

/// The version `tool` begins with.
pub fn first_version(tool: &Tool) -> Version {
    Version {
        bundle: tool.bundle().hash(),
        rules: tool.rules_hash(),
        parents: Vec::new(),
    }
}

/// The two operations with which the author publishes `version` as the tool's
/// `nth`, called `version-<their place in the author's log>`.
pub fn publishing(nth: u64, author: Author, version: Version) -> [ReceivedVersionOp; 2] {
    let head = VersionOp::SetBranchHead {
        branch: Branch::Main,
        version: version.hash(),
    };
    let op = |seq: u64, op| ReceivedVersionOp {
        hash: op_hash(&format!("version-{seq}")),
        author,
        seq,
        timestamp: seq,
        op,
    };
    [
        op(2 * nth, VersionOp::Version(version)),
        op(2 * nth + 1, head),
    ]
}

/// Publishes the version these fixtures' operations are written under, as
/// the author's device does when the tool is created.
pub fn released(store: ToolStore) -> ToolStore {
    let tool = store.tool();
    for op in publishing(0, tool.genesis().author, first_version(tool)) {
        store.receive_version(&op).unwrap();
    }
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
    let files = TestTool::new()
        .ui("style.css", style)
        .public_topic("items")
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        )
        .op(
            "items",
            "remove-item",
            r#"{ "type": "object", "required": ["item"] }"#,
            VALIDATE_REMOVE,
        )
        .notify("items", "remove-item", NOTIFY_REMOVE)
        .ephemeral(
            "items",
            "typing",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        )
        .private_topic("secrets")
        .ephemeral(
            "secrets",
            "typing",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        )
        .op(
            "secrets",
            "add-item",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        );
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

/// A permutation of its own for each seed, the same every run.
pub fn shuffled(count: usize, seed: u64) -> Vec<usize> {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut order: Vec<usize> = (0..count).collect();
    for last in (1..count).rev() {
        order.swap(last, (next() % (last as u64 + 1)) as usize);
    }
    order
}

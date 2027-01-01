// Each test file uses a different part of these.
#![allow(dead_code)]

use std::sync::Arc;

use tool::{
    Author, GenesisNonce, Op, OpHash, RulesHash, Tool, TopicId, WrittenOp, testing::TestTool,
};
use tool_store::{Branch, ReceivedOp, ReceivedVersionOp, ToolStore, Version, VersionOp};

pub fn author(name: &str) -> Author {
    Author::fictional(name)
}

pub fn op_hash(name: &str) -> OpHash {
    OpHash::of(name.as_bytes())
}

pub fn log_id(name: &str) -> tool::LogId {
    tool::LogId::of_author(author(name))
}

pub fn the_tools_author() -> Author {
    author("the tool's author")
}

pub fn list_rules() -> RulesHash {
    static RULES: std::sync::LazyLock<RulesHash> =
        std::sync::LazyLock::new(|| list_tool("").rules_hash());
    *RULES
}

fn authored_by(author: Author, files: TestTool) -> Tool {
    files
        .bundle()
        .with_genesis_of(author, GenesisNonce::from([0; 16]))
        .compile()
        .unwrap()
}

pub fn first_version(tool: &Tool) -> Version {
    Version {
        bundle: tool.bundle().hash(),
        rules: tool.rules_hash(),
        parents: Vec::new(),
    }
}

/// Called `version-<their place in the author's log>`.
pub fn publish_version_ops(
    version_index: u64,
    author: Author,
    version: Version,
) -> [ReceivedVersionOp; 2] {
    let set_head = VersionOp::SetBranchHead {
        branch: Branch::Main,
        version: version.hash(),
        takes_place_of: Vec::new(),
        seen_author_changes: Vec::new(),
    };
    let op = |seq: u64, op| ReceivedVersionOp {
        hash: op_hash(&format!("version-{seq}")),
        author,
        seq,
        timestamp: seq,
        is_by_an_author: true,
        op,
    };
    [
        op(2 * version_index, VersionOp::Version(version)),
        op(2 * version_index + 1, set_head),
    ]
}

pub fn with_first_version_published(store: ToolStore) -> ToolStore {
    let tool = store.tool();
    for op in publish_version_ops(0, tool.genesis().author, first_version(tool)) {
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

pub fn list_tool(style: &str) -> Arc<Tool> {
    list_tool_of(the_tools_author(), style)
}

pub fn list_tool_of(author: Author, style: &str) -> Arc<Tool> {
    let files = TestTool::new()
        .ui("style.css", style)
        .open_topic("items")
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
        .group_topic("secrets")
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

/// Called `{by}-{seq}`.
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

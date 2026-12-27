//! A tool's checks play its rules in an `InMemoryTopic`, a device in a
//! `ToolStore`: both must accept the same, or a tool that passes its checks
//! does something else once installed.

mod fixtures;

use std::sync::Arc;

use fixtures::{author, op_hash, the_tools_author, whole_logs, with_first_version_published};
use serde_json::{Value, json};
use tool::{GenesisNonce, InMemoryTopic, Op, OpHash, Tool, WrittenOp, testing::TestTool};
use tool_store::{Database, ReceivedOp, ToolStore};

const SCHEMA: &str = r#"{ "type": "object" }"#;

fn list_with_thanks() -> Arc<Tool> {
    let tool = TestTool::new()
        .public_topic("items")
        .op(
            "items",
            "add-item",
            SCHEMA,
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        )
        .op(
            "items",
            "remove-item",
            SCHEMA,
            "export function validate(op, ctx) {
                return ctx.get(op.payload.item).type === 'add-item';
            }",
        )
        .op(
            "items",
            "thank",
            SCHEMA,
            "export function validate(op, ctx) {
                return ctx.getLog(op.payload.last, 2).length === 2;
            }",
        )
        .bundle()
        .with_genesis_of(the_tools_author(), GenesisNonce::from([0; 16]))
        .compile()
        .unwrap();
    Arc::new(tool)
}

struct Written {
    by: &'static str,
    seq: u64,
    op_type: &'static str,
    payload: Value,
    accepted: bool,
}

impl Written {
    fn name(&self) -> String {
        format!("{}-{}", self.by, self.seq)
    }

    fn as_received(&self, tool: &Tool) -> ReceivedOp {
        ReceivedOp {
            seq: self.seq,
            op: Op {
                hash: op_hash(&self.name()),
                timestamp: self.seq,
                written: WrittenOp {
                    author: author(self.by),
                    op_type: self.op_type.to_string(),
                    payload: self.payload.clone(),
                    blobs: Vec::new(),
                    rules: tool.rules_hash(),
                },
            },
        }
    }
}

// Whoever is refused writes nothing after it: a device refuses the rest of
// their log, and an in-memory topic does not.
fn written_naming_what_was_accepted_and_refused() -> Vec<Written> {
    let adds = |text: &str| json!({ "text": text });
    let removes = |item: &str| json!({ "item": op_hash(item) });
    let thanks = |last: &str| json!({ "last": op_hash(last) });
    let written = |by, seq, op_type, payload, accepted| Written {
        by,
        seq,
        op_type,
        payload,
        accepted,
    };
    vec![
        written("marta", 0, "add-item", adds("pomes"), true),
        written("marta", 1, "add-item", adds("pa"), true),
        written("berta", 0, "add-item", adds("  "), false),
        written("joan", 0, "remove-item", removes("marta-0"), true),
        written("anna", 0, "remove-item", removes("berta-0"), false),
        written("pau", 0, "remove-item", removes("joan-0"), false),
        written("nuria", 0, "thank", thanks("marta-1"), true),
        written("jordi", 0, "thank", thanks("marta-0"), false),
        written("marc", 0, "thank", thanks("berta-0"), false),
    ]
}

fn accepted_by_an_in_memory_topic(tool: &Tool, written: &[Written]) -> Vec<bool> {
    let mut in_memory_topic = InMemoryTopic::new(tool, "items");
    written
        .iter()
        .map(|written| {
            let ReceivedOp { op, .. } = written.as_received(tool);
            let accepted = in_memory_topic.validate(&op.written).is_accepted();
            if accepted {
                in_memory_topic.add_accepted_op(op.hash, op.written);
            } else {
                in_memory_topic.record_refused_op(op.hash);
            }
            accepted
        })
        .collect()
}

fn accepted_by_a_device<'a>(
    tool: &Arc<Tool>,
    written: &[Written],
    as_they_arrive: impl Iterator<Item = &'a Written>,
) -> Vec<bool> {
    let store = with_first_version_published(
        ToolStore::new(tool.clone(), Database::open_in_memory().unwrap()).unwrap(),
    );
    let topic = store
        .topics
        .subscribe_to_public_topic("items", "")
        .unwrap()
        .id();
    for arrived in as_they_arrive {
        store.receive(&topic, &arrived.as_received(tool)).unwrap();
    }
    let valid: Vec<OpHash> = whole_logs(&store, &topic)
        .into_iter()
        .flat_map(|log| log.ops)
        .map(|op| op.hash)
        .collect();
    written
        .iter()
        .map(|written| valid.contains(&op_hash(&written.name())))
        .collect()
}

#[test]
fn an_in_memory_topic_and_a_device_accept_the_same_operations() {
    let tool = list_with_thanks();
    let written = written_naming_what_was_accepted_and_refused();
    let meant: Vec<bool> = written.iter().map(|written| written.accepted).collect();

    assert_eq!(accepted_by_an_in_memory_topic(&tool, &written), meant);
    assert_eq!(accepted_by_a_device(&tool, &written, written.iter()), meant);
    assert_eq!(
        accepted_by_a_device(&tool, &written, written.iter().rev()),
        meant
    );
}

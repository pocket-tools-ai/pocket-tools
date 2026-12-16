//! A tool's scenarios and checks play its rules in a `Playground`, and a
//! device applies them in a `ToolStore`: a rule must see the same earlier
//! operations in both, or a tool that passes its checks does something else
//! once installed.

mod fixtures;

use std::{collections::BTreeMap, sync::Arc};

use fixtures::{author, op_hash, released, the_tools_author};
use serde_json::{Value, json};
use tool::{GenesisNonce, Op, OpHash, Playground, Tool, ToolBundle, WrittenOp};
use tool_store::{Database, ReceivedOp, ToolStore};

const SCHEMA: &str = r#"{ "type": "object" }"#;

/// A list where an item is removed by naming it, and whoever has written
/// twice is thanked by naming the last they wrote: one rule reads with
/// `ctx.get`, the other with `ctx.getLog`.
fn list_with_thanks() -> Arc<Tool> {
    let files = [
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        ("topics/items/ops/add-item/schema.json", SCHEMA),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
        ("topics/items/ops/remove-item/schema.json", SCHEMA),
        (
            "topics/items/ops/remove-item/validate.js",
            "export function validate(op, ctx) {
                return ctx.get(op.payload.item).type === 'add-item';
            }",
        ),
        ("topics/items/ops/thank/schema.json", SCHEMA),
        (
            "topics/items/ops/thank/validate.js",
            "export function validate(op, ctx) {
                return ctx.getLog(op.payload.last, 2).length === 2;
            }",
        ),
    ];
    let files: BTreeMap<String, Vec<u8>> = files
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    let tool = ToolBundle::new(files)
        .unwrap()
        .made_by(the_tools_author(), GenesisNonce::from([0; 16]))
        .compile()
        .unwrap();
    Arc::new(tool)
}

/// What whoever goes by `by` writes at `seq` of their log, called
/// `{by}-{seq}`, having seen only the operations called `deps` and what
/// those build on.
struct Written {
    by: &'static str,
    seq: u64,
    op_type: &'static str,
    payload: Value,
    deps: &'static [&'static str],
    accepted: bool,
}

impl Written {
    fn name(&self) -> String {
        format!("{}-{}", self.by, self.seq)
    }

    fn as_received(&self, tool: &Tool) -> ReceivedOp {
        ReceivedOp {
            seq: self.seq,
            deps: self.deps.iter().map(|dep| op_hash(dep)).collect(),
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
// their log, and a playground only keeps what was accepted.
fn written_without_everyone_having_seen_everything() -> Vec<Written> {
    let adds = |text: &str| json!({ "text": text });
    let removes = |item: &str| json!({ "item": op_hash(item) });
    let thanks = |last: &str| json!({ "last": op_hash(last) });
    let written = |by, seq, op_type, payload, deps, accepted| Written {
        by,
        seq,
        op_type,
        payload,
        deps,
        accepted,
    };
    vec![
        written("marta", 0, "add-item", adds("pomes"), &[], true),
        written("marta", 1, "add-item", adds("pa"), &[], true),
        // Joan has seen nothing, Anna the item itself.
        written("joan", 0, "remove-item", removes("marta-0"), &[], false),
        written(
            "anna",
            0,
            "remove-item",
            removes("marta-0"),
            &["marta-0"],
            true,
        ),
        // Seen as an earlier operation of a log Pau has seen further in,
        // and of Marta's own.
        written(
            "pau",
            0,
            "remove-item",
            removes("marta-0"),
            &["marta-1"],
            true,
        ),
        written("marta", 2, "remove-item", removes("marta-0"), &[], true),
        // Seen through what Laia had seen.
        written("laia", 0, "add-item", adds("oli"), &["marta-0"], true),
        written(
            "pere",
            0,
            "remove-item",
            removes("marta-0"),
            &["laia-0"],
            true,
        ),
        // Laia and Marta wrote these without seeing each other's.
        written(
            "rosa",
            0,
            "remove-item",
            removes("laia-0"),
            &["marta-2"],
            false,
        ),
        written("nuria", 0, "thank", thanks("marta-1"), &["marta-1"], true),
        written("jordi", 0, "thank", thanks("marta-1"), &["marta-0"], false),
        // Anna had seen Marta's first and Pau her second, neither her third.
        written(
            "marc",
            0,
            "thank",
            thanks("marta-1"),
            &["anna-0", "pau-0"],
            true,
        ),
        written(
            "carme",
            0,
            "thank",
            thanks("marta-2"),
            &["anna-0", "pau-0"],
            false,
        ),
    ]
}

fn accepted_by_a_playground(tool: &Tool, written: &[Written]) -> Vec<bool> {
    let mut playground = Playground::new(tool, "items");
    written
        .iter()
        .map(|written| {
            let ReceivedOp { deps, op, .. } = written.as_received(tool);
            let accepted = playground.validate(&op.written, &deps).is_ok();
            if accepted {
                playground.keep(op.hash, op.written, &deps);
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
    let store =
        released(ToolStore::new(tool.clone(), Database::open_in_memory().unwrap()).unwrap());
    let topic = store.topics.topic("items", "").unwrap().id;
    for arrived in as_they_arrive {
        store.receive(&topic, &arrived.as_received(tool)).unwrap();
    }
    let valid: Vec<OpHash> = store
        .logs
        .whole_logs(&topic)
        .unwrap()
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
fn a_playground_and_a_device_accept_the_same_operations() {
    let tool = list_with_thanks();
    let written = written_without_everyone_having_seen_everything();
    let meant: Vec<bool> = written.iter().map(|written| written.accepted).collect();

    assert_eq!(accepted_by_a_playground(&tool, &written), meant);
    assert_eq!(accepted_by_a_device(&tool, &written, written.iter()), meant);
    assert_eq!(
        accepted_by_a_device(&tool, &written, written.iter().rev()),
        meant
    );
}

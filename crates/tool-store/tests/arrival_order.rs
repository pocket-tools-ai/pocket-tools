//! Every device gets the same operations in its own order, so whatever
//! order they arrive in must end in the same verdicts: chains of steps,
//! steps on refused operations, operations under rules that arrive later,
//! and many operations waiting for one.

mod fixtures;

use std::collections::BTreeMap;

use fixtures::{author, op_hash, the_tools_author, whole_logs};
use serde_json::{Value, json};
use tool::{BlobHash, GenesisNonce, Op, OpHash, RulesHash, Tool, ToolBundle, TopicId, WrittenOp};
use tool_store::{Database, ReceivedOp, ReceivedVersionOp, ToolStore, VersionOp};

const SCHEMA: &str = r#"{ "type": "object" }"#;
const ANY_TEXT: &str = "export function validate(op) { return op.payload.text.trim().length > 0; }";
const SHORT_TEXT: &str = "export function validate(op) { return op.payload.text.trim().length > 0 && op.payload.text.length < 5; }";
const STEP: &str = "export function validate(op, ctx) {
    let step = ctx.get(op.payload.after);
    while (step.type === 'step') step = ctx.get(step.payload.after);
    return step.type === 'add-item';
}";
const THANK: &str =
    "export function validate(op, ctx) { return ctx.getLog(op.payload.last, 2).length === 2; }";

fn files(add_item: &str) -> BTreeMap<String, Vec<u8>> {
    [
        (
            "view/ui/manifest.json",
            r#"{ "name": "Ordre", "icon": "icon.svg" }"#,
        ),
        ("view/ui/icon.svg", "<svg/>"),
        ("rules/topics/items/topic.json", r#"{ "private": false }"#),
        ("rules/topics/items/ops/add-item/schema.json", SCHEMA),
        ("rules/topics/items/ops/add-item/validate.js", add_item),
        ("rules/topics/items/ops/step/schema.json", SCHEMA),
        ("rules/topics/items/ops/step/validate.js", STEP),
        ("rules/topics/items/ops/thank/schema.json", SCHEMA),
        ("rules/topics/items/ops/thank/validate.js", THANK),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect()
}

/// A tool that began taking any text, and its next version, which takes
/// only short ones.
fn versions() -> (Tool, Tool) {
    let first = ToolBundle::new(files(ANY_TEXT))
        .unwrap()
        .made_by(the_tools_author(), GenesisNonce::from([0; 16]))
        .compile()
        .unwrap();
    let stricter = ToolBundle::new(files(SHORT_TEXT))
        .unwrap()
        .as_version_after(&first)
        .compile()
        .unwrap();
    (first, stricter)
}

enum Arrival {
    Version(ReceivedVersionOp),
    Op(ReceivedOp),
}

fn version(seq: u64, tool: &Tool) -> Arrival {
    Arrival::Version(ReceivedVersionOp {
        hash: op_hash(&format!("version-{seq}")),
        author: the_tools_author(),
        seq,
        timestamp: seq,
        op: VersionOp::Version {
            bundle: tool.bundle().hash(),
            parts: tool.parts(),
            accepts: None,
        },
    })
}

/// What `by` wrote at `seq` under `rules`, called `{by}-{seq}`, naming a
/// blob of that name, which a store stops naming once it refuses it.
fn written(by: &str, seq: u64, rules: RulesHash, op_type: &str, payload: Value) -> Arrival {
    let name = format!("{by}-{seq}");
    Arrival::Op(ReceivedOp {
        seq,
        op: Op {
            hash: op_hash(&name),
            timestamp: seq,
            written: WrittenOp {
                author: author(by),
                op_type: op_type.to_string(),
                payload,
                blobs: vec![BlobHash::of(name.as_bytes())],
                rules,
            },
        },
    })
}

fn arrivals(first: &Tool, stricter: &Tool) -> Vec<Arrival> {
    let (old, new) = (first.rules_hash(), stricter.rules_hash());
    let adds = |by: &str, seq, rules, text: &str| {
        written(by, seq, rules, "add-item", json!({ "text": text }))
    };
    let steps = |by: &str, seq, rules, after: &str| {
        written(by, seq, rules, "step", json!({ "after": op_hash(after) }))
    };
    let mut arrivals = vec![
        version(0, first),
        version(1, stricter),
        adds("marta", 0, old, "pomes"),
        adds("marta", 1, old, "  "),
        adds("marta", 2, old, "pa"),
        steps("joan", 0, old, "marta-0"),
        steps("anna", 0, old, "joan-0"),
        steps("pau", 0, old, "marta-1"),
        steps("pere", 0, old, "pau-0"),
        adds("joan", 1, new, "un text llarg"),
        adds("anna", 1, new, "ous"),
        adds("anna", 2, old, "oli"),
        steps("laia", 0, old, "anna-1"),
        written(
            "rita",
            0,
            new,
            "thank",
            json!({ "last": op_hash("anna-1") }),
        ),
        written(
            "rita",
            1,
            new,
            "thank",
            json!({ "last": op_hash("marta-0") }),
        ),
    ];
    for waiter in 0..6 {
        arrivals.push(steps(&format!("waiter{waiter}"), 0, old, "marta-0"));
    }
    arrivals
}

// What is valid, and what is not refused: valid or still held.
#[derive(Debug, PartialEq)]
struct Verdicts {
    valid: Vec<OpHash>,
    not_refused: Vec<BlobHash>,
}

fn verdicts_after(order: &[usize]) -> Verdicts {
    let (first, stricter) = versions();
    let arrivals = arrivals(&first, &stricter);
    let store = ToolStore::new(stricter.into(), Database::open_in_memory().unwrap()).unwrap();
    let topic: TopicId = store.topics.topic("items", "").unwrap().id();
    for &index in order {
        match &arrivals[index] {
            Arrival::Version(version) => store.receive_version(version).unwrap(),
            Arrival::Op(op) => store.receive(&topic, op).unwrap(),
        }
    }
    let mut valid: Vec<OpHash> = whole_logs(&store, &topic)
        .into_iter()
        .flat_map(|log| log.ops)
        .map(|op| op.hash)
        .collect();
    valid.sort();
    let mut not_refused: Vec<BlobHash> = store
        .blobs_named()
        .unwrap()
        .into_iter()
        .map(|named| named.blob)
        .collect();
    not_refused.sort();
    Verdicts { valid, not_refused }
}

// A permutation of its own for each seed, the same every run.
fn shuffled(count: usize, seed: u64) -> Vec<usize> {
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

fn sorted(names: &[&str]) -> Vec<OpHash> {
    let mut hashes: Vec<OpHash> = names.iter().map(|name| op_hash(name)).collect();
    hashes.sort();
    hashes
}

#[test]
fn the_order_operations_arrive_in_changes_no_verdict() {
    let (first, stricter) = versions();
    let count = arrivals(&first, &stricter).len();
    let in_order = verdicts_after(&(0..count).collect::<Vec<_>>());
    let mut expected = vec![
        "marta-0",
        "joan-0",
        "anna-0",
        "anna-1",
        "rita-0",
        "waiter0-0",
        "waiter1-0",
        "waiter2-0",
        "waiter3-0",
        "waiter4-0",
        "waiter5-0",
    ];
    expected.sort();
    assert_eq!(in_order.valid, sorted(&expected));
    // Nothing waits once all is in: everything else was refused.
    let mut valid_blobs: Vec<BlobHash> = expected
        .iter()
        .map(|name| BlobHash::of(name.as_bytes()))
        .collect();
    valid_blobs.sort();
    assert_eq!(in_order.not_refused, valid_blobs);

    let newest_first = verdicts_after(&(0..count).rev().collect::<Vec<_>>());
    assert_eq!(newest_first, in_order);
    for seed in 0..150 {
        let order = shuffled(count, seed);
        assert_eq!(verdicts_after(&order), in_order, "{order:?}");
    }
}

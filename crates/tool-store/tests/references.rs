mod fixtures;

use std::{collections::BTreeMap, sync::Arc};

use fixtures::{author, op_hash, released, the_tools_author, whole_logs};
use serde_json::{Value, json};
use tool::{
    BlobHash, GenesisNonce, InvalidReference, MissingOp, Op, OpHash, Tool, ToolBundle, TopicId,
    WrittenOp,
};
use tool_store::{Database, ReceivedOp, Rejection, StoreError, ToolStore};

const SCHEMA: &str = r#"{ "type": "object" }"#;

/// Items, and what refers to them: a `step` names the one before it in
/// `after`, back to an item, as the moves of a game do; `thank` reads its
/// author's last two items.
fn chain_tool() -> Arc<Tool> {
    let files = [
        (
            "view/ui/manifest.json",
            r#"{ "name": "Cadena", "icon": "icon.svg" }"#,
        ),
        ("view/ui/icon.svg", "<svg/>"),
        ("rules/topics/items/topic.json", r#"{ "private": false }"#),
        ("rules/topics/items/ops/add-item/schema.json", SCHEMA),
        (
            "rules/topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
        ("rules/topics/items/ops/step/schema.json", SCHEMA),
        (
            "rules/topics/items/ops/step/validate.js",
            "export function validate(op, ctx) {
                let step = ctx.get(op.payload.after);
                while (step.type === 'step') {
                    step = ctx.get(step.payload.after);
                }
                return step.type === 'add-item';
            }",
        ),
        ("rules/topics/items/ops/thank/schema.json", SCHEMA),
        (
            "rules/topics/items/ops/thank/validate.js",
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

struct Chain {
    store: ToolStore,
    topic: TopicId,
}

fn chain() -> Chain {
    let tool = chain_tool();
    let store = released(ToolStore::new(tool, Database::open_in_memory().unwrap()).unwrap());
    let topic = store.topics.topic("items", "").unwrap().id();
    Chain { store, topic }
}

// A store stops naming the blobs of an operation once it refuses it, which
// is what tells a refused operation from one that still waits: neither is
// in a log.
fn blob_of(op: &str) -> BlobHash {
    BlobHash::of(op.as_bytes())
}

/// What `by` wrote at `seq`, called `{by}-{seq}`.
fn written(chain: &Chain, by: &str, seq: u64, op_type: &str, payload: Value) -> ReceivedOp {
    let name = format!("{by}-{seq}");
    ReceivedOp {
        seq,
        op: Op {
            hash: op_hash(&name),
            timestamp: seq,
            written: WrittenOp {
                author: author(by),
                op_type: op_type.to_string(),
                payload,
                blobs: vec![blob_of(&name)],
                rules: chain.store.tool().rules_hash(),
            },
        },
    }
}

fn adds(chain: &Chain, by: &str, seq: u64, text: &str) -> ReceivedOp {
    written(chain, by, seq, "add-item", json!({ "text": text }))
}

fn steps(chain: &Chain, by: &str, seq: u64, after: &str) -> ReceivedOp {
    written(chain, by, seq, "step", json!({ "after": op_hash(after) }))
}

impl Chain {
    fn receive(&self, received: ReceivedOp) {
        self.store.receive(&self.topic, &received).unwrap();
    }

    /// The valid operations, by name, in the order of their hashes.
    fn valid(&self) -> Vec<OpHash> {
        let mut hashes: Vec<OpHash> = whole_logs(&self.store, &self.topic)
            .into_iter()
            .flat_map(|log| log.ops)
            .map(|op| op.hash)
            .collect();
        hashes.sort();
        hashes
    }

    fn is_refused(&self, op: &str) -> bool {
        let named = self.store.blobs_named().unwrap();
        !named.iter().any(|named| named.blob == blob_of(op))
    }

    fn is_held(&self, op: &str) -> bool {
        !self.is_refused(op) && !self.valid().contains(&op_hash(op))
    }
}

/// The operations called by these names, in the order of their hashes.
fn ops(names: &[&str]) -> Vec<OpHash> {
    let mut hashes: Vec<OpHash> = names.iter().map(|name| op_hash(name)).collect();
    hashes.sort();
    hashes
}

#[test]
fn an_op_that_names_nothing_becomes_valid() {
    let chain = chain();
    chain.receive(adds(&chain, "marta", 0, "pomes"));
    assert_eq!(chain.valid(), ops(&["marta-0"]));
}

#[test]
fn an_op_waits_for_its_authors_previous_op() {
    let chain = chain();
    chain.receive(adds(&chain, "marta", 1, "pa"));
    assert!(chain.is_held("marta-1"));

    chain.receive(adds(&chain, "marta", 0, "pomes"));
    assert_eq!(chain.valid(), ops(&["marta-0", "marta-1"]));
}

#[test]
fn everything_after_a_rejected_op_in_its_authors_log_is_rejected() {
    let chain = chain();
    chain.receive(adds(&chain, "marta", 0, ""));

    chain.receive(adds(&chain, "marta", 1, "pa"));
    assert!(chain.is_refused("marta-1"));
    chain.receive(adds(&chain, "marta", 2, "oli"));
    assert!(chain.is_refused("marta-2"));
    assert!(chain.valid().is_empty());
}

#[test]
fn an_op_naming_one_that_has_not_arrived_is_held_until_it_is_valid() {
    let chain = chain();
    chain.receive(steps(&chain, "joan", 0, "marta-0"));
    assert!(chain.is_held("joan-0"));

    chain.receive(adds(&chain, "marta", 0, "pomes"));
    assert_eq!(chain.valid(), ops(&["joan-0", "marta-0"]));
}

#[test]
fn an_op_naming_one_that_is_held_waits_with_it() {
    let chain = chain();
    chain.receive(adds(&chain, "marta", 1, "pa"));
    chain.receive(steps(&chain, "joan", 0, "marta-1"));
    assert!(chain.is_held("joan-0"));

    chain.receive(adds(&chain, "marta", 0, "pomes"));
    assert_eq!(chain.valid(), ops(&["joan-0", "marta-0", "marta-1"]));
}

#[test]
fn a_chain_arriving_newest_first_becomes_valid_when_its_first_arrives() {
    let chain = chain();
    chain.receive(steps(&chain, "pau", 0, "anna-0"));
    chain.receive(steps(&chain, "anna", 0, "joan-0"));
    chain.receive(steps(&chain, "joan", 0, "marta-0"));
    for held in ["pau-0", "anna-0", "joan-0"] {
        assert!(chain.is_held(held), "{held}");
    }

    chain.receive(adds(&chain, "marta", 0, "pomes"));
    assert_eq!(
        chain.valid(),
        ops(&["marta-0", "joan-0", "anna-0", "pau-0"])
    );
}

#[test]
fn a_chain_on_a_refused_first_is_refused_all_along() {
    let chain = chain();
    chain.receive(steps(&chain, "anna", 0, "joan-0"));
    chain.receive(steps(&chain, "joan", 0, "marta-0"));

    chain.receive(adds(&chain, "marta", 0, ""));
    for refused in ["marta-0", "joan-0", "anna-0"] {
        assert!(chain.is_refused(refused), "{refused}");
    }
}

#[test]
fn a_rule_reading_a_log_waits_for_the_operation_it_names() {
    let chain = chain();
    let thanks = |chain: &Chain| {
        written(
            chain,
            "joan",
            0,
            "thank",
            json!({ "last": op_hash("marta-1") }),
        )
    };
    chain.receive(thanks(&chain));
    chain.receive(adds(&chain, "marta", 1, "pa"));
    assert!(chain.is_held("joan-0"));

    chain.receive(adds(&chain, "marta", 0, "pomes"));
    assert_eq!(chain.valid(), ops(&["joan-0", "marta-0", "marta-1"]));
}

#[test]
fn an_op_naming_one_that_ends_up_refused_is_refused() {
    let chain = chain();
    chain.receive(steps(&chain, "joan", 0, "marta-0"));
    assert!(chain.is_held("joan-0"));

    chain.receive(adds(&chain, "marta", 0, "  "));
    assert!(chain.is_refused("marta-0"));
    assert!(chain.is_refused("joan-0"));
}

// A device that does not follow the other topic never learns where the
// operation is, so none may answer for it: every device holds it alike.
#[test]
fn an_op_naming_one_of_another_topic_waits_for_ever() {
    let chain = chain();
    let elsewhere = chain.store.topics.topic("items", "elsewhere").unwrap().id();
    chain.receive(steps(&chain, "joan", 0, "marta-0"));
    assert!(chain.is_held("joan-0"));

    chain
        .store
        .receive(&elsewhere, &adds(&chain, "marta", 0, "pa"))
        .unwrap();
    assert!(chain.is_held("joan-0"));

    // Nor is the versions topic's own.
    chain.receive(steps(&chain, "anna", 0, "version-1"));
    assert!(chain.is_held("anna-0"));
    assert!(chain.valid().is_empty());
}

fn refused_by_rules(drafted: Result<WrittenOp, StoreError>) -> Option<InvalidReference> {
    match drafted {
        Err(StoreError::Rejected(Rejection::Rules(tool::Rejection::InvalidReference(why)))) => {
            Some(why)
        }
        _ => None,
    }
}

#[test]
fn a_draft_names_only_operations_this_device_has_valid_in_its_topic() {
    let chain = chain();
    let draft = |after: Value| {
        chain.store.draft(
            &chain.topic,
            &author("me"),
            "step",
            json!({ "after": after }),
            Vec::new(),
        )
    };
    let names = |name: &str| draft(json!(op_hash(name)));
    assert!(matches!(
        names("marta-0"),
        Err(StoreError::NamesMissingOp(MissingOp(missing))) if missing == op_hash("marta-0")
    ));

    chain.receive(adds(&chain, "marta", 1, "pa"));
    assert!(matches!(
        names("marta-1"),
        Err(StoreError::NamesMissingOp(MissingOp(missing))) if missing == op_hash("marta-1")
    ));

    chain.receive(adds(&chain, "marta", 0, "pomes"));
    assert!(names("marta-1").is_ok());

    chain.receive(adds(&chain, "joan", 0, " "));
    assert_eq!(
        refused_by_rules(names("joan-0")),
        Some(InvalidReference::NamesRejectedOp(op_hash("joan-0")))
    );

    let elsewhere = chain.store.topics.topic("items", "elsewhere").unwrap().id();
    chain
        .store
        .receive(&elsewhere, &adds(&chain, "anna", 0, "oli"))
        .unwrap();
    assert!(matches!(
        names("anna-0"),
        Err(StoreError::NamesMissingOp(MissingOp(missing))) if missing == op_hash("anna-0")
    ));

    assert_eq!(
        refused_by_rules(draft(json!("pomes"))),
        Some(InvalidReference::NamesNoOp("pomes".to_string()))
    );
}

/// What `by` signed at `seq` beside `{by}-{seq}`, forking their log there:
/// called `{by}-{seq}-fork`.
fn forks(chain: &Chain, by: &str, seq: u64, text: &str) -> ReceivedOp {
    let mut fork = adds(chain, by, seq, text);
    let name = format!("{by}-{seq}-fork");
    fork.op.hash = op_hash(&name);
    fork.op.written.blobs = vec![blob_of(&name)];
    fork
}

#[test]
fn a_log_forked_before_it_is_judged_is_refused_from_the_fork_on_whatever_comes_first() {
    let arrivals = [
        ["marta-1", "marta-1-fork", "marta-2", "marta-0"],
        ["marta-2", "marta-1-fork", "marta-1", "marta-0"],
        ["marta-1-fork", "marta-2", "marta-1", "marta-0"],
    ];
    for order in arrivals {
        let chain = chain();
        for name in order {
            chain.receive(match name {
                "marta-0" => adds(&chain, "marta", 0, "pomes"),
                "marta-1" => adds(&chain, "marta", 1, "pa"),
                "marta-1-fork" => forks(&chain, "marta", 1, "oli"),
                _ => adds(&chain, "marta", 2, "sal"),
            });
        }
        assert_eq!(chain.valid(), ops(&["marta-0"]), "{order:?}");
        for refused in ["marta-1", "marta-1-fork", "marta-2"] {
            assert!(chain.is_refused(refused), "{refused} in {order:?}");
        }
    }
}

// A valid operation is never taken back: the rules of others may have read
// it. Only what was not judged yet goes with the fork.
#[test]
fn a_fork_found_after_the_first_was_valid_refuses_the_rest() {
    let chain = chain();
    chain.receive(adds(&chain, "marta", 0, "pomes"));
    chain.receive(adds(&chain, "marta", 1, "pa"));
    chain.receive(forks(&chain, "marta", 1, "oli"));
    chain.receive(adds(&chain, "marta", 2, "sal"));
    assert_eq!(chain.valid(), ops(&["marta-0", "marta-1"]));
    assert!(chain.is_refused("marta-1-fork"));
    assert!(chain.is_refused("marta-2"));
}

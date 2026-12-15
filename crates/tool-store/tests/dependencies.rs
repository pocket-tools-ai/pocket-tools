mod fixtures;

use fixtures::{list_tool, op_hash, published, released};
use serde_json::json;
use tool::{BlobHash, OpHash};
use tool_store::{Database, ReceivedOp, ToolStore, TopicId};

fn list() -> (ToolStore, TopicId) {
    let database = Database::open_in_memory().unwrap();
    let store = released(ToolStore::new(list_tool(""), database).unwrap());
    let topic = store.operations.topic("items", "").unwrap().id;
    (store, topic)
}

// A store stops naming the blobs of an operation once it refuses it, which
// is what tells a refused operation from one that still waits: neither is
// in a log.
fn blob_of(op: &str) -> BlobHash {
    BlobHash::of(op.as_bytes())
}

/// What `author` adds at `seq`, called `{author}-{seq}`. The list's rules
/// refuse an empty text.
fn adds(author: &str, seq: u64, text: &str, deps: &[&str]) -> ReceivedOp {
    let mut adds = published(author, seq, "add-item", json!({ "text": text }), deps);
    adds.op.blobs = vec![blob_of(&format!("{author}-{seq}"))];
    adds
}

fn receive(store: &ToolStore, topic: &TopicId, received: ReceivedOp) {
    store.receive(topic, &received).unwrap();
}

/// The operations called by these names, in the order of their hashes.
fn ops(names: &[&str]) -> Vec<OpHash> {
    let mut hashes: Vec<OpHash> = names.iter().map(|name| op_hash(name)).collect();
    hashes.sort();
    hashes
}

fn valid(store: &ToolStore, topic: &TopicId) -> Vec<OpHash> {
    let mut hashes: Vec<OpHash> = store
        .operations
        .logs(topic)
        .unwrap()
        .into_iter()
        .flat_map(|log| log.ops)
        .map(|op| op.hash)
        .collect();
    hashes.sort();
    hashes
}

fn is_refused(store: &ToolStore, op: &str) -> bool {
    let named = store.operations.blobs_named().unwrap();
    !named.iter().any(|named| named.blob == blob_of(op))
}

#[test]
fn an_op_that_builds_on_nothing_becomes_valid() {
    let (store, topic) = list();
    receive(&store, &topic, adds("marta", 0, "pomes", &[]));
    assert_eq!(valid(&store, &topic), ops(&["marta-0"]));
}

#[test]
fn an_op_waits_for_its_authors_previous_op() {
    let (store, topic) = list();
    receive(&store, &topic, adds("marta", 1, "pa", &[]));
    assert!(valid(&store, &topic).is_empty());
    assert!(!is_refused(&store, "marta-1"));

    receive(&store, &topic, adds("marta", 0, "pomes", &[]));
    assert_eq!(valid(&store, &topic), ops(&["marta-0", "marta-1"]));
}

#[test]
fn an_op_waits_for_a_dependency_that_has_not_arrived() {
    let (store, topic) = list();
    receive(&store, &topic, adds("joan", 0, "pa", &["marta-0"]));
    assert!(valid(&store, &topic).is_empty());
    assert!(!is_refused(&store, "joan-0"));

    receive(&store, &topic, adds("marta", 0, "pomes", &[]));
    assert_eq!(valid(&store, &topic), ops(&["joan-0", "marta-0"]));
}

#[test]
fn an_op_built_on_a_rejected_dependency_is_rejected() {
    let (store, topic) = list();
    receive(&store, &topic, adds("marta", 0, "", &[]));
    assert!(is_refused(&store, "marta-0"));

    receive(&store, &topic, adds("joan", 0, "pa", &["marta-0"]));
    assert!(is_refused(&store, "joan-0"));
    assert!(valid(&store, &topic).is_empty());
}

#[test]
fn everything_after_a_rejected_op_in_its_authors_log_is_rejected() {
    let (store, topic) = list();
    receive(&store, &topic, adds("marta", 0, "", &[]));

    receive(&store, &topic, adds("marta", 1, "pa", &[]));
    assert!(is_refused(&store, "marta-1"));
    receive(&store, &topic, adds("marta", 2, "oli", &[]));
    assert!(is_refused(&store, "marta-2"));
    assert!(valid(&store, &topic).is_empty());
}

#[test]
fn a_rejected_dependency_wins_over_one_still_missing() {
    let (store, topic) = list();
    receive(&store, &topic, adds("marta", 0, "", &[]));

    let deps = ["not-arrived", "marta-0"];
    receive(&store, &topic, adds("joan", 0, "pa", &deps));
    assert!(is_refused(&store, "joan-0"));
}

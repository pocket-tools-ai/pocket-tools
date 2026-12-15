mod fixtures;

use fixtures::{list_tool, published, released};
use serde_json::json;
use tool::BlobHash;
use tool_store::{Database, Op, ToolStore, TopicId};

fn list() -> (ToolStore, TopicId) {
    let database = Database::open_in_memory().unwrap();
    let store = released(ToolStore::new(list_tool(""), database).unwrap());
    let topic = store.operations.topic("items", "").unwrap().id;
    (store, topic)
}

// A store stops naming the blobs of an operation once it refuses it, which
// is what tells a refused operation from one that still waits: neither is
// in a log.
fn blob_of(hash: &str) -> BlobHash {
    BlobHash::from(*blake3::hash(hash.as_bytes()).as_bytes())
}

/// What `author` adds at `seq`, with the hash `{author}-{seq}`. The list's
/// rules refuse an empty text.
fn adds(author: &str, seq: u64, text: &str, deps: &[&str]) -> (u64, Op) {
    let mut op = published(author, seq, "add-item", json!({ "text": text }), deps);
    op.blobs = vec![blob_of(&op.hash)];
    (seq, op)
}

fn receive(store: &ToolStore, topic: &TopicId, (seq, op): (u64, Op)) {
    store.receive(topic, seq, &op).unwrap();
}

fn valid(store: &ToolStore, topic: &TopicId) -> Vec<String> {
    let mut hashes: Vec<String> = store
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

fn is_refused(store: &ToolStore, hash: &str) -> bool {
    let named = store.operations.blobs_named().unwrap();
    !named.iter().any(|named| named.blob == blob_of(hash))
}

#[test]
fn an_op_that_builds_on_nothing_becomes_valid() {
    let (store, topic) = list();
    receive(&store, &topic, adds("marta", 0, "pomes", &[]));
    assert_eq!(valid(&store, &topic), ["marta-0"]);
}

#[test]
fn an_op_waits_for_its_authors_previous_op() {
    let (store, topic) = list();
    receive(&store, &topic, adds("marta", 1, "pa", &[]));
    assert!(valid(&store, &topic).is_empty());
    assert!(!is_refused(&store, "marta-1"));

    receive(&store, &topic, adds("marta", 0, "pomes", &[]));
    assert_eq!(valid(&store, &topic), ["marta-0", "marta-1"]);
}

#[test]
fn an_op_waits_for_a_dependency_that_has_not_arrived() {
    let (store, topic) = list();
    receive(&store, &topic, adds("joan", 0, "pa", &["marta-0"]));
    assert!(valid(&store, &topic).is_empty());
    assert!(!is_refused(&store, "joan-0"));

    receive(&store, &topic, adds("marta", 0, "pomes", &[]));
    assert_eq!(valid(&store, &topic), ["joan-0", "marta-0"]);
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

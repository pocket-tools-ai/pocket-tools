use serde_json::json;
use tool_node::{
    Op, Status, Store, StoredOp, Topic,
    processors::dependencies::{Rejection, Verdict, process},
};

const NETWORK: &str = "network";
const TOPIC: &str = "topic";

fn store() -> Store {
    let store = Store::open_in_memory().unwrap();
    let topic = Topic {
        topic_ref: TOPIC.to_string(),
        topic_type: "words".to_string(),
        key: String::new(),
    };
    store.insert_topic(NETWORK, &topic).unwrap();
    store
}

fn receive(store: &Store, hash: &str, author: &str, seq: u64, deps: &[&str]) -> StoredOp {
    let op = Op {
        hash: hash.to_string(),
        author: author.to_string(),
        timestamp: seq,
        op_type: "add-word".to_string(),
        payload: json!({}),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
    };
    store.insert_received(NETWORK, TOPIC, seq, &op).unwrap();
    store.op(NETWORK, hash).unwrap().unwrap()
}

fn status(store: &Store, hash: &str) -> Status {
    store.op(NETWORK, hash).unwrap().unwrap().status
}

#[test]
fn an_op_that_builds_on_nothing_is_ready() {
    let store = store();
    let first = receive(&store, "a0", "marta", 0, &[]);
    assert_eq!(process(&store, NETWORK, &first).unwrap(), Verdict::Ready);
    assert_eq!(status(&store, "a0"), Status::Received);
}

#[test]
fn an_op_waits_for_its_authors_previous_op() {
    let store = store();
    let second = receive(&store, "a1", "marta", 1, &[]);
    assert_eq!(process(&store, NETWORK, &second).unwrap(), Verdict::Waiting);

    receive(&store, "a0", "marta", 0, &[]);
    assert_eq!(process(&store, NETWORK, &second).unwrap(), Verdict::Waiting);

    store.set_status("a0", Status::Valid).unwrap();
    assert_eq!(process(&store, NETWORK, &second).unwrap(), Verdict::Ready);
}

#[test]
fn an_op_waits_for_a_dependency_that_has_not_arrived() {
    let store = store();
    let reply = receive(&store, "b0", "joan", 0, &["a0"]);
    assert_eq!(process(&store, NETWORK, &reply).unwrap(), Verdict::Waiting);

    receive(&store, "a0", "marta", 0, &[]);
    assert_eq!(process(&store, NETWORK, &reply).unwrap(), Verdict::Waiting);

    store.set_status("a0", Status::Valid).unwrap();
    assert_eq!(process(&store, NETWORK, &reply).unwrap(), Verdict::Ready);
}

#[test]
fn an_op_built_on_a_rejected_dependency_is_rejected() {
    let store = store();
    receive(&store, "a0", "marta", 0, &[]);
    store.set_status("a0", Status::Rejected).unwrap();

    let reply = receive(&store, "b0", "joan", 0, &["a0"]);
    assert_eq!(
        process(&store, NETWORK, &reply).unwrap(),
        Verdict::Rejected(Rejection::DependencyRejected("a0".to_string()))
    );
    assert_eq!(status(&store, "b0"), Status::Rejected);
}

#[test]
fn everything_after_a_rejected_op_in_its_authors_log_is_rejected() {
    let store = store();
    receive(&store, "a0", "marta", 0, &[]);
    store.set_status("a0", Status::Rejected).unwrap();

    let second = receive(&store, "a1", "marta", 1, &[]);
    assert_eq!(
        process(&store, NETWORK, &second).unwrap(),
        Verdict::Rejected(Rejection::PredecessorRejected)
    );
    let third = receive(&store, "a2", "marta", 2, &[]);
    assert_eq!(
        process(&store, NETWORK, &third).unwrap(),
        Verdict::Rejected(Rejection::PredecessorRejected)
    );
}

#[test]
fn a_rejected_dependency_wins_over_one_still_missing() {
    let store = store();
    receive(&store, "a0", "marta", 0, &[]);
    store.set_status("a0", Status::Rejected).unwrap();

    let reply = receive(&store, "b0", "joan", 0, &["not-arrived", "a0"]);
    assert!(matches!(
        process(&store, NETWORK, &reply).unwrap(),
        Verdict::Rejected(Rejection::DependencyRejected(_))
    ));
}

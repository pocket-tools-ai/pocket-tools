use serde_json::json;
use tool_node::{
    Database, Op, Status, StoredOp, Topic,
    processors::dependencies::{Rejection, Verdict, process},
};

const NETWORK: &str = "network";
const TOPIC: &str = "topic";

fn database() -> Database {
    let database = Database::open_in_memory().unwrap();
    let topic = Topic {
        topic_ref: TOPIC.to_string(),
        topic_type: "words".to_string(),
        key: String::new(),
    };
    database.insert_topic(NETWORK, &topic).unwrap();
    database
}

fn receive(database: &Database, hash: &str, author: &str, seq: u64, deps: &[&str]) -> StoredOp {
    let op = Op {
        hash: hash.to_string(),
        author: author.to_string(),
        timestamp: seq,
        op_type: "add-word".to_string(),
        payload: json!({}),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
    };
    database.insert_received(NETWORK, TOPIC, seq, &op).unwrap();
    database.op(NETWORK, hash).unwrap().unwrap()
}

fn status(database: &Database, hash: &str) -> Status {
    database.op(NETWORK, hash).unwrap().unwrap().status
}

#[test]
fn an_op_that_builds_on_nothing_is_ready() {
    let database = database();
    let first = receive(&database, "a0", "marta", 0, &[]);
    assert_eq!(process(&database, NETWORK, &first).unwrap(), Verdict::Ready);
    assert_eq!(status(&database, "a0"), Status::Received);
}

#[test]
fn an_op_waits_for_its_authors_previous_op() {
    let database = database();
    let second = receive(&database, "a1", "marta", 1, &[]);
    assert_eq!(
        process(&database, NETWORK, &second).unwrap(),
        Verdict::Waiting
    );

    receive(&database, "a0", "marta", 0, &[]);
    assert_eq!(
        process(&database, NETWORK, &second).unwrap(),
        Verdict::Waiting
    );

    database.set_status("a0", Status::Valid).unwrap();
    assert_eq!(
        process(&database, NETWORK, &second).unwrap(),
        Verdict::Ready
    );
}

#[test]
fn an_op_waits_for_a_dependency_that_has_not_arrived() {
    let database = database();
    let reply = receive(&database, "b0", "joan", 0, &["a0"]);
    assert_eq!(
        process(&database, NETWORK, &reply).unwrap(),
        Verdict::Waiting
    );

    receive(&database, "a0", "marta", 0, &[]);
    assert_eq!(
        process(&database, NETWORK, &reply).unwrap(),
        Verdict::Waiting
    );

    database.set_status("a0", Status::Valid).unwrap();
    assert_eq!(process(&database, NETWORK, &reply).unwrap(), Verdict::Ready);
}

#[test]
fn an_op_built_on_a_rejected_dependency_is_rejected() {
    let database = database();
    receive(&database, "a0", "marta", 0, &[]);
    database.set_status("a0", Status::Rejected).unwrap();

    let reply = receive(&database, "b0", "joan", 0, &["a0"]);
    assert_eq!(
        process(&database, NETWORK, &reply).unwrap(),
        Verdict::Rejected(Rejection::DependencyRejected("a0".to_string()))
    );
    assert_eq!(status(&database, "b0"), Status::Rejected);
}

#[test]
fn everything_after_a_rejected_op_in_its_authors_log_is_rejected() {
    let database = database();
    receive(&database, "a0", "marta", 0, &[]);
    database.set_status("a0", Status::Rejected).unwrap();

    let second = receive(&database, "a1", "marta", 1, &[]);
    assert_eq!(
        process(&database, NETWORK, &second).unwrap(),
        Verdict::Rejected(Rejection::PredecessorRejected)
    );
    let third = receive(&database, "a2", "marta", 2, &[]);
    assert_eq!(
        process(&database, NETWORK, &third).unwrap(),
        Verdict::Rejected(Rejection::PredecessorRejected)
    );
}

#[test]
fn a_rejected_dependency_wins_over_one_still_missing() {
    let database = database();
    receive(&database, "a0", "marta", 0, &[]);
    database.set_status("a0", Status::Rejected).unwrap();

    let reply = receive(&database, "b0", "joan", 0, &["not-arrived", "a0"]);
    assert!(matches!(
        process(&database, NETWORK, &reply).unwrap(),
        Verdict::Rejected(Rejection::DependencyRejected(_))
    ));
}

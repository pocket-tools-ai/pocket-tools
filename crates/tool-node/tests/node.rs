mod fixtures;

use std::time::Duration;

use fixtures::{list_rules, list_tool, published, released};
use futures::{Stream, StreamExt};
use serde_json::json;
use tool_node::{Database, Log, NodeError, Op, Rejection, ToolStore, Topic, TopicId};

fn list_with(database: Database) -> ToolStore {
    released(ToolStore::new(list_tool(""), database).unwrap())
}

fn list() -> ToolStore {
    list_with(Database::open_in_memory().unwrap())
}

async fn next<T>(stream: &mut (impl Stream<Item = T> + Unpin)) -> T {
    tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await
        .expect("the stream yields in time")
        .expect("the stream is still open")
}

/// Every author's log in the topic: all first, then what was added.
fn watch_logs(tool: &ToolStore, topic: &TopicId) -> impl Stream<Item = Vec<Log>> + Unpin {
    Box::pin(tool.watch_logs(topic).map(Result::unwrap))
}

fn hashes(logs: Vec<Log>) -> Vec<String> {
    logs.into_iter()
        .flat_map(|log| log.ops)
        .map(|op| op.hash)
        .collect()
}

async fn stays_quiet<T>(stream: &mut (impl Stream<Item = T> + Unpin)) -> bool {
    tokio::time::timeout(Duration::from_millis(100), stream.next())
        .await
        .is_err()
}

#[tokio::test]
async fn each_topic_is_listed_once_in_the_order_it_was_opened() {
    let tool = list();
    assert_eq!(tool.topics().unwrap(), Vec::new());

    let shared = tool.topic("items", "").unwrap();
    let second = tool.topic("items", "weekend").unwrap();
    tool.topic("items", "").unwrap();
    assert_eq!(tool.topics().unwrap(), vec![shared, second]);
}

#[tokio::test]
async fn a_tool_never_writes_a_group_change() {
    let tool = list();
    let secrets = tool
        .space("secrets", TopicId::from(blake3::hash(b"a space")))
        .unwrap()
        .id;

    let forged = tool.prepare(
        &secrets,
        "me",
        "add-member",
        &json!({ "member": "me" }),
        &[],
    );
    assert!(matches!(
        forged,
        Err(NodeError::Rejected(Rejection::Rules(
            tool::Rejection::GroupOp(_)
        )))
    ));

    // Nor is one somebody else wrote taken in, whatever it says.
    let theirs = published("joan", 0, "add-member", json!({ "member": "joan" }), &[]);
    tool.receive(&secrets, 0, &theirs).unwrap();
    assert!(tool.logs(&secrets).unwrap().is_empty());
}

#[tokio::test]
async fn a_topic_must_be_of_one_of_the_tools_types() {
    let refused = list().topic("songs", "");
    assert!(matches!(refused, Err(NodeError::UnknownTopicType(_))));
}

#[tokio::test]
async fn a_log_sends_everything_first_and_then_only_what_is_new() {
    let tool = list();
    let topic = tool.topic("items", "").unwrap().id;
    tool.receive(
        &topic,
        0,
        &published("marta", 0, "add-item", json!({ "text": "pomes" }), &[]),
    )
    .unwrap();
    tool.receive(
        &topic,
        1,
        &published(
            "marta",
            1,
            "add-item",
            json!({ "text": "pa" }),
            &["marta-0"],
        ),
    )
    .unwrap();

    let mut logs = watch_logs(&tool, &topic);
    let first = next(&mut logs).await;
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].author, "marta");
    let texts: Vec<_> = first[0]
        .ops
        .iter()
        .map(|op| op.payload["text"].clone())
        .collect();
    assert_eq!(texts, vec![json!("pomes"), json!("pa")]);

    tool.receive(
        &topic,
        2,
        &published(
            "marta",
            2,
            "add-item",
            json!({ "text": "oli" }),
            &["marta-1"],
        ),
    )
    .unwrap();
    let added = next(&mut logs).await;
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].ops.len(), 1);
    assert_eq!(added[0].ops[0].payload, json!({ "text": "oli" }));
}

#[tokio::test]
async fn an_empty_topic_still_sends_its_empty_snapshot() {
    let tool = list();
    let topic = tool.topic("items", "").unwrap().id;
    let mut logs = watch_logs(&tool, &topic);
    assert_eq!(next(&mut logs).await, Vec::new());
    assert!(stays_quiet(&mut logs).await);
}

#[tokio::test]
async fn a_write_elsewhere_sends_nothing() {
    let tool = list();
    let topic = tool.topic("items", "").unwrap().id;
    let other_topic = tool.topic("items", "other").unwrap().id;
    tool.receive(
        &topic,
        0,
        &published("marta", 0, "add-item", json!({ "text": "pomes" }), &[]),
    )
    .unwrap();

    let mut logs = watch_logs(&tool, &topic);
    next(&mut logs).await;

    tool.receive(
        &other_topic,
        0,
        &published("joan", 0, "add-item", json!({ "text": "pa" }), &[]),
    )
    .unwrap();
    assert!(stays_quiet(&mut logs).await);
}

#[tokio::test]
async fn what_the_rules_refuse_never_shows() {
    let tool = list();
    let topic = tool.topic("items", "").unwrap().id;
    tool.receive(
        &topic,
        0,
        &published("marta", 0, "add-item", json!({ "text": 3 }), &[]),
    )
    .unwrap();
    tool.receive(
        &topic,
        0,
        &published("joan", 0, "add-item", json!({ "text": "  " }), &[]),
    )
    .unwrap();

    assert_eq!(tool.logs(&topic).unwrap(), Vec::new());
}

#[tokio::test]
async fn validate_can_look_at_what_an_operation_refers_to() {
    let tool = list();
    let topic = tool.topic("items", "").unwrap().id;
    tool.receive(
        &topic,
        0,
        &published("marta", 0, "add-item", json!({ "text": "pomes" }), &[]),
    )
    .unwrap();
    tool.receive(
        &topic,
        0,
        &published(
            "joan",
            0,
            "remove-item",
            json!({ "item": "marta-0" }),
            &["marta-0"],
        ),
    )
    .unwrap();
    tool.receive(
        &topic,
        0,
        &published(
            "anna",
            0,
            "remove-item",
            json!({ "item": "never-existed" }),
            &[],
        ),
    )
    .unwrap();

    let authors: Vec<_> = tool
        .logs(&topic)
        .unwrap()
        .into_iter()
        .map(|log| log.author)
        .collect();
    assert_eq!(authors, ["marta", "joan"]);
}

#[tokio::test]
async fn data_survives_reopening_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("node.db");
    let open = || Database::open(&database).map(list_with);

    let topic = open().unwrap().topic("items", "").unwrap();

    assert_eq!(open().unwrap().topics().unwrap(), vec![topic]);
}

fn from_peer(hash: &str, seq: u64, text: &str, deps: &[&str]) -> Op {
    Op {
        hash: hash.to_string(),
        author: "joan".to_string(),
        timestamp: seq,
        op_type: "add-item".to_string(),
        payload: json!({ "text": text }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        blobs: Vec::new(),
        rules: list_rules(),
    }
}

#[tokio::test]
async fn ops_from_a_peer_that_arrive_out_of_order_are_held_until_they_fit() {
    let tool = list();
    let topic = tool.topic("items", "").unwrap().id;
    let mut logs = watch_logs(&tool, &topic);
    assert_eq!(next(&mut logs).await, Vec::new());

    tool.receive(&topic, 1, &from_peer("j1", 1, "pa", &["j0"]))
        .unwrap();
    assert!(stays_quiet(&mut logs).await);

    tool.receive(&topic, 0, &from_peer("j0", 0, "pomes", &[]))
        .unwrap();
    assert_eq!(hashes(next(&mut logs).await), ["j0", "j1"]);
}

#[tokio::test]
async fn a_peers_invalid_op_stops_the_rest_of_their_log() {
    let tool = list();
    let topic = tool.topic("items", "").unwrap().id;

    tool.receive(&topic, 0, &from_peer("j0", 0, "pomes", &[]))
        .unwrap();
    tool.receive(&topic, 1, &from_peer("j1", 1, "   ", &["j0"]))
        .unwrap();
    tool.receive(&topic, 2, &from_peer("j2", 2, "oli", &["j1"]))
        .unwrap();

    assert_eq!(hashes(tool.logs(&topic).unwrap()), ["j0"]);
}

#[tokio::test]
async fn the_same_type_and_key_give_the_same_topic_on_every_device() {
    let martas = list();
    let joans = list();
    let on_martas = martas.topic("items", "").unwrap();
    let on_joans = joans.topic("items", "").unwrap();
    assert_eq!(on_martas, on_joans);

    let keyed = martas.topic("items", "weekend").unwrap();
    assert_ne!(keyed.id, on_martas.id);
}

#[tokio::test]
async fn nothing_is_taken_in_for_a_topic_this_device_has_not_worked_out() {
    let tool = list();
    let unsubscribed = tool_node::TopicId::from(blake3::hash(b"someone else's topic"));

    let received = tool.receive(&unsubscribed, 0, &from_peer("j0", 0, "pomes", &[]));
    assert!(matches!(received, Err(NodeError::UnknownTopic(_))));

    let prepared = tool.prepare(
        &unsubscribed,
        "me",
        "add-item",
        &json!({ "text": "pa" }),
        &[],
    );
    assert!(matches!(prepared, Err(NodeError::UnknownTopic(_))));
}

#[tokio::test]
async fn work_left_unfinished_is_finished_on_opening() {
    let database = Database::open_in_memory().unwrap();
    let topic = Topic {
        id: list_tool("").topic_id("items", "").unwrap(),
        topic_type: "items".to_string(),
        key: String::new(),
    };
    database.insert_topic(&topic).unwrap();
    // The app stopped before judging either.
    database
        .insert_received(&topic.id, 0, &from_peer("j0", 0, "pomes", &[]))
        .unwrap();
    database
        .insert_received(&topic.id, 1, &from_peer("j1", 1, "pa", &["j0"]))
        .unwrap();

    let reopened = list_with(database);
    let texts: Vec<_> = reopened
        .logs(&topic.id)
        .unwrap()
        .into_iter()
        .flat_map(|log| log.ops)
        .map(|op| op.payload["text"].clone())
        .collect();
    assert_eq!(texts, vec![json!("pomes"), json!("pa")]);
}

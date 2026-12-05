mod fixtures;

use std::{sync::Arc, time::Duration};

use fixtures::{list_tool, published};
use futures::{Stream, StreamExt};
use node::{Node, NodeError, Op, Store, ToolData};
use sandbox::QuickJsSandbox;
use schema::CachedJsonSchema;
use serde_json::json;

fn node() -> Node {
    Node::with_store(
        Store::open_in_memory().unwrap(),
        Arc::new(CachedJsonSchema::default()),
        Arc::new(QuickJsSandbox::default()),
    )
}

fn list(node: &Node) -> ToolData {
    node.tool(list_tool(""))
}

async fn next<T>(stream: &mut (impl Stream<Item = T> + Unpin)) -> T {
    tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await
        .expect("the stream yields in time")
        .expect("the stream is still open")
}

async fn stays_quiet<T>(stream: &mut (impl Stream<Item = T> + Unpin)) -> bool {
    tokio::time::timeout(Duration::from_millis(100), stream.next())
        .await
        .is_err()
}

#[tokio::test]
async fn topics_are_sent_whole_when_the_list_changes() {
    let node = node();
    let tool = list(&node);
    let mut topics = Box::pin(tool.topics());
    assert_eq!(next(&mut topics).await, Vec::new());

    let shared = tool.topic("items", "").unwrap();
    assert_eq!(next(&mut topics).await, vec![shared.clone()]);

    let second = tool.topic("items", "weekend").unwrap();
    assert_eq!(next(&mut topics).await, vec![shared.clone(), second]);

    tool.topic("items", "").unwrap();
    assert!(stays_quiet(&mut topics).await);
}

#[tokio::test]
async fn a_topic_must_be_of_one_of_the_tools_types() {
    let node = node();
    let refused = list(&node).topic("songs", "");
    assert!(matches!(refused, Err(NodeError::UnknownTopicType(_))));
}

#[tokio::test]
async fn a_log_sends_everything_first_and_then_only_what_is_new() {
    let node = node();
    let tool = list(&node);
    let topic = tool.topic("items", "").unwrap().topic_ref;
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

    let mut log = Box::pin(tool.log(&topic, "marta"));
    let texts: Vec<_> = next(&mut log)
        .await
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
    let added = next(&mut log).await;
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].payload, json!({ "text": "oli" }));
}

#[tokio::test]
async fn an_empty_log_still_sends_its_empty_snapshot() {
    let node = node();
    let tool = list(&node);
    let topic = tool.topic("items", "").unwrap().topic_ref;
    let mut log = Box::pin(tool.log(&topic, "nobody"));
    assert_eq!(next(&mut log).await, Vec::new());
    assert!(stays_quiet(&mut log).await);
}

#[tokio::test]
async fn a_write_elsewhere_sends_nothing() {
    let node = node();
    let tool = list(&node);
    let topic = tool.topic("items", "").unwrap().topic_ref;
    let other_topic = tool.topic("items", "other").unwrap().topic_ref;
    tool.receive(
        &topic,
        0,
        &published("marta", 0, "add-item", json!({ "text": "pomes" }), &[]),
    )
    .unwrap();

    let mut authors = Box::pin(tool.authors(&topic));
    assert_eq!(next(&mut authors).await, vec!["marta".to_string()]);
    let mut log = Box::pin(tool.log(&topic, "marta"));
    next(&mut log).await;

    tool.receive(
        &other_topic,
        0,
        &published("joan", 0, "add-item", json!({ "text": "pa" }), &[]),
    )
    .unwrap();
    assert!(stays_quiet(&mut log).await);
    assert!(stays_quiet(&mut authors).await);
}

#[tokio::test]
async fn what_the_rules_refuse_never_shows() {
    let node = node();
    let tool = list(&node);
    let topic = tool.topic("items", "").unwrap().topic_ref;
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

    let mut authors = Box::pin(tool.authors(&topic));
    assert_eq!(next(&mut authors).await, Vec::<String>::new());
}

#[tokio::test]
async fn validate_can_look_at_what_an_operation_refers_to() {
    let node = node();
    let tool = list(&node);
    let topic = tool.topic("items", "").unwrap().topic_ref;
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

    let mut authors = Box::pin(tool.authors(&topic));
    assert_eq!(
        next(&mut authors).await,
        vec!["marta".to_string(), "joan".to_string()]
    );
}

#[tokio::test]
async fn tools_that_only_look_different_share_their_data() {
    let node = node();
    let plain = node.tool(list_tool(""));
    let restyled = node.tool(list_tool("h1 { color: red }"));
    let topic = plain.topic("items", "").unwrap();

    let mut seen_by_restyled = Box::pin(restyled.topics());
    assert_eq!(next(&mut seen_by_restyled).await, vec![topic]);
}

#[tokio::test]
async fn deleting_a_tools_data_empties_its_streams() {
    let node = node();
    let tool = list(&node);
    tool.topic("items", "").unwrap();
    let mut topics = Box::pin(tool.topics());
    assert_eq!(next(&mut topics).await.len(), 1);

    tool.delete().unwrap();
    assert_eq!(next(&mut topics).await, Vec::new());
}

#[tokio::test]
async fn data_survives_reopening_the_encrypted_file() {
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("node.db");
    let key = [7u8; 32];
    let open = |key: &[u8; 32]| {
        Node::open(
            &database,
            key,
            Arc::new(CachedJsonSchema::default()),
            Arc::new(QuickJsSandbox::default()),
        )
    };

    let topic = {
        let node = open(&key).unwrap();
        list(&node).topic("items", "").unwrap()
    };

    let reopened = open(&key).unwrap();
    let mut topics = Box::pin(list(&reopened).topics());
    assert_eq!(next(&mut topics).await, vec![topic]);
    drop(topics);
    drop(reopened);

    assert!(open(&[8u8; 32]).is_err());
    let on_disk = std::fs::read(&database).unwrap();
    assert!(!on_disk.windows(5).any(|window| window == b"items"));
}

fn from_peer(hash: &str, seq: u64, text: &str, deps: &[&str]) -> Op {
    Op {
        hash: hash.to_string(),
        author: "joan".to_string(),
        timestamp: seq,
        op_type: "add-item".to_string(),
        payload: json!({ "text": text }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
    }
}

#[tokio::test]
async fn ops_from_a_peer_that_arrive_out_of_order_are_held_until_they_fit() {
    let node = node();
    let tool = list(&node);
    let topic = tool.topic("items", "").unwrap().topic_ref;
    let mut log = Box::pin(tool.log(&topic, "joan"));
    assert_eq!(next(&mut log).await, Vec::new());

    tool.receive(&topic, 1, &from_peer("j1", 1, "pa", &["j0"]))
        .unwrap();
    assert!(stays_quiet(&mut log).await);

    tool.receive(&topic, 0, &from_peer("j0", 0, "pomes", &[]))
        .unwrap();
    let hashes: Vec<_> = next(&mut log).await.into_iter().map(|op| op.hash).collect();
    assert_eq!(hashes, vec!["j0", "j1"]);
}

#[tokio::test]
async fn a_peers_invalid_op_stops_the_rest_of_their_log() {
    let node = node();
    let tool = list(&node);
    let topic = tool.topic("items", "").unwrap().topic_ref;

    tool.receive(&topic, 0, &from_peer("j0", 0, "pomes", &[]))
        .unwrap();
    tool.receive(&topic, 1, &from_peer("j1", 1, "   ", &["j0"]))
        .unwrap();
    tool.receive(&topic, 2, &from_peer("j2", 2, "oli", &["j1"]))
        .unwrap();

    let mut log = Box::pin(tool.log(&topic, "joan"));
    let hashes: Vec<_> = next(&mut log).await.into_iter().map(|op| op.hash).collect();
    assert_eq!(hashes, vec!["j0"]);
}

#[tokio::test]
async fn the_same_type_and_key_give_the_same_topic_on_every_device() {
    let marta = node();
    let joan = node();
    let on_martas = list(&marta).topic("items", "").unwrap();
    let on_joans = list(&joan).topic("items", "").unwrap();
    assert_eq!(on_martas, on_joans);

    let keyed = list(&marta).topic("items", "weekend").unwrap();
    assert_ne!(keyed.topic_ref, on_martas.topic_ref);
}

#[test]
fn the_type_is_part_of_the_topic() {
    assert_ne!(
        node::topic_ref("network", "items", "a"),
        node::topic_ref("network", "games", "a")
    );
    assert_ne!(
        node::topic_ref("network", "item", "sa"),
        node::topic_ref("network", "items", "a")
    );
    assert_ne!(
        node::topic_ref("network", "items", ""),
        node::topic_ref("other network", "items", "")
    );
}

#[tokio::test]
async fn nothing_is_taken_in_for_a_topic_this_device_has_not_worked_out() {
    let node = node();
    let tool = list(&node);
    let unfollowed = node::topic_ref("someone else's network", "items", "");

    let received = tool.receive(&unfollowed, 0, &from_peer("j0", 0, "pomes", &[]));
    assert!(matches!(received, Err(NodeError::UnknownTopic(_))));

    let prepared = tool.prepare(
        &unfollowed,
        "me",
        "add-item",
        &json!({ "text": "pa" }),
        vec![],
    );
    assert!(matches!(prepared, Err(NodeError::UnknownTopic(_))));
}

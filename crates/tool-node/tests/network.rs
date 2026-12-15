mod fixtures;

use std::{path::Path, time::Duration};

use fixtures::{open_list, open_list_through, until_writable};
use serde_json::json;
use tool_node::{
    Credentials, Op, Rejection, StoreError, ToolNode, ToolNodeError, TopicId, testing::MemRelay,
};

/// The list on its author's device.
async fn open(dir: &Path, credentials: &Credentials) -> ToolNode {
    open_list(dir, credentials, credentials).await
}

/// The list on its author's device, kept in step with the relay.
async fn open_through(dir: &Path, credentials: &Credentials, relay: &MemRelay) -> ToolNode {
    open_list_through(dir, credentials, credentials, Some(relay.relays())).await
}

/// What `author` published in the topic, as this node has it now.
fn ops_by(node: &ToolNode, topic: &TopicId, author: &str) -> Vec<Op> {
    node.store()
        .operations
        .logs(topic)
        .unwrap()
        .into_iter()
        .find(|log| log.author == author)
        .map(|log| log.ops)
        .unwrap_or_default()
}

/// What `author` published in the topic, once this node has some of it.
async fn until_ops_by(node: &ToolNode, topic: &TopicId, author: &str) -> Vec<Op> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let ops = ops_by(node, topic, author);
            if !ops.is_empty() {
                return ops;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the operations arrived in time")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_published_operation_reaches_the_log_signed_by_this_device() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network.topic("items", "").await.unwrap();

    let hash = network
        .publish(
            &items.id,
            "add-item",
            json!({ "text": "pomes" }),
            Vec::new(),
        )
        .await
        .unwrap();

    let ops = ops_by(&network, &items.id, &network.author());
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].hash, hash);
    assert_eq!(ops[0].author, network.author());
    assert_eq!(ops[0].payload, json!({ "text": "pomes" }));
    network.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn each_operation_depends_on_the_previous_heads() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network.topic("items", "").await.unwrap();
    let first = network
        .publish(
            &items.id,
            "add-item",
            json!({ "text": "pomes" }),
            Vec::new(),
        )
        .await
        .unwrap();
    network
        .publish(&items.id, "add-item", json!({ "text": "pa" }), Vec::new())
        .await
        .unwrap();

    let ops = ops_by(&network, &items.id, &network.author());
    assert_eq!(ops[1].deps, vec![first]);
    network.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn rules_reach_what_the_payload_refers_to_through_the_heads() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network.topic("items", "").await.unwrap();
    let pomes = network
        .publish(
            &items.id,
            "add-item",
            json!({ "text": "pomes" }),
            Vec::new(),
        )
        .await
        .unwrap();
    network
        .publish(&items.id, "add-item", json!({ "text": "pa" }), Vec::new())
        .await
        .unwrap();

    // `pomes` is no longer a head: only `pa` is.
    network
        .publish(
            &items.id,
            "remove-item",
            json!({ "item": pomes }),
            Vec::new(),
        )
        .await
        .unwrap();

    let ops = ops_by(&network, &items.id, &network.author());
    assert_eq!(ops.len(), 3);
    let seen_by_tools = serde_json::to_value(&ops[2]).unwrap();
    assert!(seen_by_tools.get("deps").is_none());
    network.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_rules_refuse_before_anything_is_signed() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network.topic("items", "").await.unwrap();

    let blank = network
        .publish(&items.id, "add-item", json!({ "text": "  " }), Vec::new())
        .await;
    assert!(matches!(
        blank,
        Err(ToolNodeError::Node(StoreError::Rejected(Rejection::Rules(
            tool::Rejection::NotTrue(_)
        ))))
    ));
    let wrong_shape = network
        .publish(&items.id, "add-item", json!({ "text": 3 }), Vec::new())
        .await;
    assert!(matches!(
        wrong_shape,
        Err(ToolNodeError::Node(StoreError::Rejected(Rejection::Rules(
            tool::Rejection::Schema(_)
        ))))
    ));

    assert_eq!(ops_by(&network, &items.id, &network.author()), Vec::new());
    network.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_is_still_there_after_reopening() {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let items = {
        let network = open(dir.path(), &credentials).await;
        let items = network.topic("items", "").await.unwrap();
        network
            .publish(
                &items.id,
                "add-item",
                json!({ "text": "pomes" }),
                Vec::new(),
            )
            .await
            .unwrap();
        network.close().await;
        items
    };

    let reopened = open(dir.path(), &credentials).await;
    reopened
        .publish(&items.id, "add-item", json!({ "text": "pa" }), Vec::new())
        .await
        .unwrap();
    let texts: Vec<_> = ops_by(&reopened, &items.id, &reopened.author())
        .into_iter()
        .map(|op| op.payload["text"].clone())
        .collect();
    assert_eq!(texts, vec![json!("pomes"), json!("pa")]);
    reopened.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_catch_up_through_the_relay() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_through(martas_dir.path(), &martas, &relay).await;
    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until_writable(&joan).await;

    let items = marta.topic("items", "").await.unwrap();
    marta
        .publish(
            &items.id,
            "add-item",
            json!({ "text": "pomes" }),
            Vec::new(),
        )
        .await
        .unwrap();

    joan.topic("items", "").await.unwrap();
    let seen = until_ops_by(&joan, &items.id, &marta.author()).await;
    assert_eq!(seen[0].payload, json!({ "text": "pomes" }));
    assert_eq!(seen[0].author, marta.author());

    joan.publish(&items.id, "add-item", json!({ "text": "pa" }), Vec::new())
        .await
        .unwrap();
    let seen = until_ops_by(&marta, &items.id, &joan.author()).await;
    assert_eq!(seen[0].payload, json!({ "text": "pa" }));
    assert_eq!(seen[0].deps.len(), 1, "Joan's item builds on Marta's");

    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_published_reaches_the_relay_before_the_tool_closes() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_through(martas_dir.path(), &martas, &relay).await;
    let items = marta.topic("items", "").await.unwrap();
    marta
        .publish(
            &items.id,
            "add-item",
            json!({ "text": "pomes" }),
            Vec::new(),
        )
        .await
        .unwrap();
    // Left at once.
    marta.close_once_delivered(Duration::from_secs(10)).await;
    assert!(
        relay.held_by(&marta.author()) >= 2,
        "her version and her item"
    );

    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    joan.topic("items", "").await.unwrap();
    let seen = until_ops_by(&joan, &items.id, &marta.author()).await;
    assert_eq!(seen[0].payload, json!({ "text": "pomes" }));
    joan.close().await;
}

async fn texts_by(node: &ToolNode, topic: &TopicId, author: &str) -> Vec<String> {
    ops_by(node, topic, author)
        .iter()
        .map(|op| op.payload["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

async fn until_texts(node: &ToolNode, topic: &TopicId, author: &str, expected: &[&str]) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while texts_by(node, topic, author).await != expected {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the texts arrived in time");
}

async fn until_members(node: &ToolNode, topic: &TopicId, expected: usize) {
    let mut members = node.members(topic).await.unwrap();
    tokio::time::timeout(
        Duration::from_secs(10),
        members.wait_for(|members| members.len() == expected),
    )
    .await
    .expect("the members changed in time")
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_private_topic_reaches_only_its_members() {
    let relay = MemRelay::default();
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let martas = Credentials::generate();
    let marta = open_through(dirs[0].path(), &martas, &relay).await;
    let joan = open_list_through(
        dirs[1].path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    let pere = open_list_through(
        dirs[2].path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until_writable(&joan).await;
    until_writable(&pere).await;

    let secrets = marta.create_space("secrets").await.unwrap();
    let topic = &secrets.id;
    // Marta shares the ref however the tool chooses to.
    joan.join_space("secrets", *topic).await.unwrap();
    pere.join_space("secrets", *topic).await.unwrap();
    let joans_bundle = joan.key_bundle().await.unwrap();
    marta
        .add_member(topic, &joans_bundle, "write")
        .await
        .unwrap();
    marta
        .publish(topic, "add-item", json!({ "text": "sorpresa" }), Vec::new())
        .await
        .unwrap();

    until_texts(&joan, topic, &marta.author(), &["sorpresa"]).await;
    until_members(&joan, topic, 2).await;
    joan.publish(topic, "add-item", json!({ "text": "pastís" }), Vec::new())
        .await
        .unwrap();
    until_texts(&marta, topic, &joan.author(), &["pastís"]).await;

    let mut martas_changes = marta.members_changed();
    marta.remove_member(topic, &joan.author()).await.unwrap();
    until_members(&marta, topic, 1).await;
    assert_eq!(
        martas_changes.try_recv().ok(),
        Some(*topic),
        "the node tells which topic's members changed"
    );
    marta
        .publish(topic, "add-item", json!({ "text": "només jo" }), Vec::new())
        .await
        .unwrap();

    // Long enough for anything that could arrive to arrive.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(texts_by(&joan, topic, &marta.author()).await, ["sorpresa"]);
    assert!(texts_by(&pere, topic, &marta.author()).await.is_empty());
    assert!(
        pere.members(topic).await.unwrap().borrow().is_empty(),
        "Pere was never let in"
    );

    for node in [&marta, &joan, &pere] {
        node.close().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn private_and_public_topics_are_reached_differently() {
    let dir = tempfile::tempdir().unwrap();
    let node = open(dir.path(), &Credentials::generate()).await;
    assert!(matches!(
        node.create_space("items").await,
        Err(ToolNodeError::Node(StoreError::PublicTopicType(_)))
    ));
    assert!(matches!(
        node.topic("secrets", "").await,
        Err(ToolNodeError::Node(StoreError::PrivateTopicType(_)))
    ));
    node.close().await;
}

/// Needs the internet: `cargo test -p tool-node --test network -- --ignored`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs n0's relay on the internet"]
async fn a_node_homes_on_the_iroh_relay_it_is_given() {
    let relay: tool_node::RelayUrl = "https://euc1-1.relay.n0.iroh.link.".parse().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let tool = fixtures::list_tool_of(&credentials.verifying_key().to_hex(), "");
    let blobs = fixtures::blobs_in(dir.path()).await;
    let node = ToolNode::open(
        tool,
        credentials,
        blobs,
        None,
        Some(relay.clone()),
        dir.path(),
    )
    .await
    .unwrap();
    tokio::time::timeout(Duration::from_secs(30), async {
        while !node.endpoint_addr().relay_urls().any(|url| *url == relay) {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await
    .expect("the node reached the relay in time");
    node.close().await;
}

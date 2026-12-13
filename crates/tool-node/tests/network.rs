mod fixtures;

use std::{path::Path, time::Duration};

use fixtures::{open_list, until_writable};
use mailbox_client::backends::mem::MemMailbox;
use serde_json::json;
use tool_node::{
    Credentials, MailboxOperation, NodeError, Op, Rejection, ToolNode, ToolNodeError, TopicId,
};

/// The list on its author's device.
async fn open(dir: &Path, credentials: &Credentials) -> ToolNode {
    open_list(dir, credentials, credentials).await
}

/// What `author` published in the topic, as this node has it now.
fn ops_by(node: &ToolNode, topic: &TopicId, author: &str) -> Vec<Op> {
    node.store()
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
        Err(ToolNodeError::Node(NodeError::Rejected(Rejection::Rules(
            tool::Rejection::NotTrue(_)
        ))))
    ));
    let wrong_shape = network
        .publish(&items.id, "add-item", json!({ "text": 3 }), Vec::new())
        .await;
    assert!(matches!(
        wrong_shape,
        Err(ToolNodeError::Node(NodeError::Rejected(Rejection::Rules(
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
async fn two_devices_catch_up_through_a_mailbox() {
    let mailbox = MemMailbox::<MailboxOperation>::new();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open(martas_dir.path(), &martas).await;
    let joan = open_list(joans_dir.path(), &Credentials::generate(), &martas).await;
    marta.add_mailbox(mailbox.client()).await;
    joan.add_mailbox(mailbox.client()).await;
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
async fn what_was_published_reaches_the_mailbox_before_the_tool_closes() {
    let mailbox = MemMailbox::<MailboxOperation>::new();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open(martas_dir.path(), &martas).await;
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
    // Reached only after publishing, and left at once.
    marta.add_mailbox(mailbox.client()).await;
    marta.close_once_delivered(Duration::from_secs(10)).await;

    let joan = open_list(joans_dir.path(), &Credentials::generate(), &martas).await;
    joan.add_mailbox(mailbox.client()).await;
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
    let mailbox = MemMailbox::<MailboxOperation>::new();
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let martas = Credentials::generate();
    let marta = open(dirs[0].path(), &martas).await;
    let joan = open_list(dirs[1].path(), &Credentials::generate(), &martas).await;
    let pere = open_list(dirs[2].path(), &Credentials::generate(), &martas).await;
    for node in [&marta, &joan, &pere] {
        node.add_mailbox(mailbox.client()).await;
    }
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

    marta.remove_member(topic, &joan.author()).await.unwrap();
    until_members(&marta, topic, 1).await;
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
        Err(ToolNodeError::Node(NodeError::PublicTopicType(_)))
    ));
    assert!(matches!(
        node.topic("secrets", "").await,
        Err(ToolNodeError::Node(NodeError::PrivateTopicType(_)))
    ));
    node.close().await;
}

/// Needs a running Dash Chat mailbox server: `MAILBOX_URL=http://127.0.0.1:3000
/// cargo test -p node --test network -- --ignored`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a mailbox server at MAILBOX_URL"]
async fn two_devices_catch_up_through_a_mailbox_server() {
    let url = std::env::var("MAILBOX_URL").expect("MAILBOX_URL is set");
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open(martas_dir.path(), &martas).await;
    let joan = open_list(joans_dir.path(), &Credentials::generate(), &martas).await;
    marta.connect_mailbox(&url).await;
    joan.connect_mailbox(&url).await;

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
    marta.close().await;
    joan.close().await;
}

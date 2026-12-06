mod fixtures;

use std::{path::Path, sync::Arc, time::Duration};

use fixtures::list_tool;
use futures::{Stream, StreamExt};
use mailbox_client::backends::mem::MemMailbox;
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use serde_json::json;
use tool_node::{Credentials, MailboxOperation, NodeError, Rejection, ToolNode, ToolNodeError};

const DATABASE_KEY: [u8; 32] = [3; 32];

async fn open(dir: &Path, credentials: &Credentials) -> ToolNode {
    ToolNode::open(
        list_tool(""),
        Arc::new(JsonSchemaValidator::default()),
        Arc::new(QuickJsSandbox::default()),
        credentials.clone(),
        dir,
        &DATABASE_KEY,
    )
    .await
    .unwrap()
}

async fn next<T>(stream: &mut (impl Stream<Item = T> + Unpin)) -> T {
    tokio::time::timeout(Duration::from_secs(10), stream.next())
        .await
        .expect("the stream yields in time")
        .expect("the stream is still open")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_published_operation_reaches_the_log_signed_by_this_device() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network.topic("items", "").await.unwrap();

    let hash = network
        .publish(
            &items.topic_ref,
            "add-item",
            json!({ "text": "pomes" }),
            vec![],
        )
        .await
        .unwrap();

    let mut log = Box::pin(network.store().log(&items.topic_ref, &network.author()));
    let ops = next(&mut log).await;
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
            &items.topic_ref,
            "add-item",
            json!({ "text": "pomes" }),
            vec![],
        )
        .await
        .unwrap();
    network
        .publish(
            &items.topic_ref,
            "add-item",
            json!({ "text": "pa" }),
            vec![],
        )
        .await
        .unwrap();

    let mut log = Box::pin(network.store().log(&items.topic_ref, &network.author()));
    let ops = next(&mut log).await;
    assert_eq!(ops[1].deps, vec![first]);
    network.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_rules_refuse_before_anything_is_signed() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network.topic("items", "").await.unwrap();

    let blank = network
        .publish(
            &items.topic_ref,
            "add-item",
            json!({ "text": "  " }),
            vec![],
        )
        .await;
    assert!(matches!(
        blank,
        Err(ToolNodeError::Node(NodeError::Rejected(
            Rejection::Validation(_)
        )))
    ));
    let wrong_shape = network
        .publish(&items.topic_ref, "add-item", json!({ "text": 3 }), vec![])
        .await;
    assert!(matches!(
        wrong_shape,
        Err(ToolNodeError::Node(NodeError::Rejected(Rejection::Schema(
            _
        ))))
    ));

    let mut log = Box::pin(network.store().log(&items.topic_ref, &network.author()));
    assert_eq!(next(&mut log).await, Vec::new());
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
                &items.topic_ref,
                "add-item",
                json!({ "text": "pomes" }),
                vec![],
            )
            .await
            .unwrap();
        network.close().await;
        items
    };

    let reopened = open(dir.path(), &credentials).await;
    reopened
        .publish(
            &items.topic_ref,
            "add-item",
            json!({ "text": "pa" }),
            vec![],
        )
        .await
        .unwrap();
    let mut log = Box::pin(reopened.store().log(&items.topic_ref, &reopened.author()));
    let texts: Vec<_> = next(&mut log)
        .await
        .into_iter()
        .map(|op| op.payload["text"].clone())
        .collect();
    assert_eq!(texts, vec![json!("pomes"), json!("pa")]);
    reopened.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_networks_database_is_encrypted() {
    let dir = tempfile::tempdir().unwrap();
    let network = open(dir.path(), &Credentials::generate()).await;
    let items = network.topic("items", "").await.unwrap();
    network
        .publish(
            &items.topic_ref,
            "add-item",
            json!({ "text": "secretword" }),
            vec![],
        )
        .await
        .unwrap();
    network.close().await;

    for file in std::fs::read_dir(dir.path()).unwrap() {
        let path = file.unwrap().path();
        let bytes = std::fs::read(&path).unwrap();
        assert!(
            !bytes.windows(10).any(|window| window == b"secretword"),
            "{} holds the text in the clear",
            path.display()
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_catch_up_through_a_mailbox() {
    let mailbox = MemMailbox::<MailboxOperation>::new();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let marta = open(martas_dir.path(), &Credentials::generate()).await;
    let joan = open(joans_dir.path(), &Credentials::generate()).await;
    marta.add_mailbox(mailbox.client()).await;
    joan.add_mailbox(mailbox.client()).await;

    let items = marta.topic("items", "").await.unwrap();
    marta
        .publish(
            &items.topic_ref,
            "add-item",
            json!({ "text": "pomes" }),
            vec![],
        )
        .await
        .unwrap();

    joan.topic("items", "").await.unwrap();
    let mut martas_log_on_joans = Box::pin(joan.store().log(&items.topic_ref, &marta.author()));
    let mut seen = next(&mut martas_log_on_joans).await;
    while seen.is_empty() {
        seen = next(&mut martas_log_on_joans).await;
    }
    assert_eq!(seen[0].payload, json!({ "text": "pomes" }));
    assert_eq!(seen[0].author, marta.author());

    joan.publish(
        &items.topic_ref,
        "add-item",
        json!({ "text": "pa" }),
        vec![],
    )
    .await
    .unwrap();
    let mut joans_log_on_martas = Box::pin(marta.store().log(&items.topic_ref, &joan.author()));
    let mut seen = next(&mut joans_log_on_martas).await;
    while seen.is_empty() {
        seen = next(&mut joans_log_on_martas).await;
    }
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
    let marta = open(martas_dir.path(), &Credentials::generate()).await;
    let items = marta.topic("items", "").await.unwrap();
    marta
        .publish(
            &items.topic_ref,
            "add-item",
            json!({ "text": "pomes" }),
            vec![],
        )
        .await
        .unwrap();
    // Reached only after publishing, and left at once.
    marta.add_mailbox(mailbox.client()).await;
    marta.close_once_delivered(Duration::from_secs(10)).await;

    let joan = open(joans_dir.path(), &Credentials::generate()).await;
    joan.add_mailbox(mailbox.client()).await;
    joan.topic("items", "").await.unwrap();
    let mut martas_log_on_joans = Box::pin(joan.store().log(&items.topic_ref, &marta.author()));
    let mut seen = next(&mut martas_log_on_joans).await;
    while seen.is_empty() {
        seen = next(&mut martas_log_on_joans).await;
    }
    assert_eq!(seen[0].payload, json!({ "text": "pomes" }));
    joan.close().await;
}

async fn texts_by(node: &ToolNode, topic: &str, author: &str) -> Vec<String> {
    let mut log = Box::pin(node.store().log(topic, author));
    next(&mut log)
        .await
        .iter()
        .map(|op| op.payload["text"].as_str().unwrap_or_default().to_string())
        .collect()
}

async fn until_texts(node: &ToolNode, topic: &str, author: &str, expected: &[&str]) {
    let mut log = Box::pin(node.store().log(topic, author));
    loop {
        let texts: Vec<String> = next(&mut log)
            .await
            .iter()
            .map(|op| op.payload["text"].as_str().unwrap_or_default().to_string())
            .collect();
        if texts == expected {
            return;
        }
    }
}

async fn until_members(node: &ToolNode, topic: &str, expected: usize) {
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
    let marta = open(dirs[0].path(), &Credentials::generate()).await;
    let joan = open(dirs[1].path(), &Credentials::generate()).await;
    let pere = open(dirs[2].path(), &Credentials::generate()).await;
    for node in [&marta, &joan, &pere] {
        node.add_mailbox(mailbox.client()).await;
    }

    let secrets = marta.create_space("secrets").await.unwrap();
    let topic = secrets.topic_ref.as_str();
    // Marta shares the ref however the tool chooses to.
    joan.join_space("secrets", topic).await.unwrap();
    pere.join_space("secrets", topic).await.unwrap();
    let joans_bundle = joan.key_bundle().await.unwrap();
    marta
        .add_member(topic, &joans_bundle, "write")
        .await
        .unwrap();
    marta
        .publish(topic, "add-item", json!({ "text": "sorpresa" }), vec![])
        .await
        .unwrap();

    until_texts(&joan, topic, &marta.author(), &["sorpresa"]).await;
    until_members(&joan, topic, 2).await;
    joan.publish(topic, "add-item", json!({ "text": "pastís" }), vec![])
        .await
        .unwrap();
    until_texts(&marta, topic, &joan.author(), &["pastís"]).await;

    marta.remove_member(topic, &joan.author()).await.unwrap();
    until_members(&marta, topic, 1).await;
    marta
        .publish(topic, "add-item", json!({ "text": "només jo" }), vec![])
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
    let marta = open(martas_dir.path(), &Credentials::generate()).await;
    let joan = open(joans_dir.path(), &Credentials::generate()).await;
    marta.connect_mailbox(&url).await;
    joan.connect_mailbox(&url).await;

    let items = marta.topic("items", "").await.unwrap();
    marta
        .publish(
            &items.topic_ref,
            "add-item",
            json!({ "text": "pomes" }),
            vec![],
        )
        .await
        .unwrap();

    joan.topic("items", "").await.unwrap();
    let mut martas_log_on_joans = Box::pin(joan.store().log(&items.topic_ref, &marta.author()));
    let mut seen = next(&mut martas_log_on_joans).await;
    while seen.is_empty() {
        seen = next(&mut martas_log_on_joans).await;
    }
    assert_eq!(seen[0].payload, json!({ "text": "pomes" }));
    marta.close().await;
    joan.close().await;
}

use std::{collections::BTreeMap, path::Path, sync::Arc, time::Duration};

use futures::{Stream, StreamExt};
use mailbox_client::backends::mem::MemMailbox;
use node::{
    Credentials, MailboxOperation, NetworkError, Node, NodeError, Rejection, Store, ToolNetwork,
};
use sandbox::QuickJsSandbox;
use schema::CachedJsonSchema;
use serde_json::json;
use tool::Tool;

const DATABASE_KEY: [u8; 32] = [3; 32];

fn list_tool() -> Arc<Tool> {
    let files = [
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
    ];
    let files: BTreeMap<String, Vec<u8>> = files
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    Arc::new(Tool::from_files(files).unwrap())
}

fn local_node(dir: &Path) -> Node {
    Node::with_store(
        Store::open(&dir.join("node.db"), &DATABASE_KEY).unwrap(),
        Arc::new(CachedJsonSchema::default()),
        Arc::new(QuickJsSandbox::default()),
    )
}

async fn open(dir: &Path, credentials: &Credentials) -> ToolNetwork {
    let data = local_node(dir).tool(list_tool());
    ToolNetwork::open_offline(data, credentials.clone(), dir, &DATABASE_KEY)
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

    let mut log = Box::pin(network.data().log(&items.topic_ref, &network.author()));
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

    let mut log = Box::pin(network.data().log(&items.topic_ref, &network.author()));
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
        Err(NetworkError::Node(NodeError::Rejected(
            Rejection::Validation(_)
        )))
    ));
    let wrong_shape = network
        .publish(&items.topic_ref, "add-item", json!({ "text": 3 }), vec![])
        .await;
    assert!(matches!(
        wrong_shape,
        Err(NetworkError::Node(NodeError::Rejected(Rejection::Schema(
            _
        ))))
    ));

    let mut log = Box::pin(network.data().log(&items.topic_ref, &network.author()));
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
    let mut log = Box::pin(reopened.data().log(&items.topic_ref, &reopened.author()));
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
    let mut martas_log_on_joans = Box::pin(joan.data().log(&items.topic_ref, &marta.author()));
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
    let mut joans_log_on_martas = Box::pin(marta.data().log(&items.topic_ref, &joan.author()));
    let mut seen = next(&mut joans_log_on_martas).await;
    while seen.is_empty() {
        seen = next(&mut joans_log_on_martas).await;
    }
    assert_eq!(seen[0].payload, json!({ "text": "pa" }));
    assert_eq!(seen[0].deps.len(), 1, "Joan's item builds on Marta's");

    marta.close().await;
    joan.close().await;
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
    marta.connect_mailbox(&url).await.unwrap();
    joan.connect_mailbox(&url).await.unwrap();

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
    let mut martas_log_on_joans = Box::pin(joan.data().log(&items.topic_ref, &marta.author()));
    let mut seen = next(&mut martas_log_on_joans).await;
    while seen.is_empty() {
        seen = next(&mut martas_log_on_joans).await;
    }
    assert_eq!(seen[0].payload, json!({ "text": "pomes" }));
    marta.close().await;
    joan.close().await;
}

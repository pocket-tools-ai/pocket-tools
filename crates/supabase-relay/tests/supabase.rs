//! Against a local Supabase: `supabase start`, then
//! `SUPABASE_URL=http://127.0.0.1:54321 SUPABASE_KEY=<publishable key>
//! cargo nextest run -p supabase-relay --run-ignored ignored-only`.

use std::{collections::BTreeMap, path::Path, sync::Arc, time::Duration};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use p2panda::Topic;
use serde_json::json;
use supabase_relay::Supabase;
use tool::{Author, BlobHash, GenesisNonce, Tool, ToolBundle};
use tool_node::{
    AuthorLog, BlobRelay, Blobs, Credentials, Got, Heights, OperationRelay, ToolNode,
    ToolNodeConfig,
};

fn supabase() -> Supabase {
    let url = std::env::var("SUPABASE_URL").expect("SUPABASE_URL is set");
    let key = std::env::var("SUPABASE_KEY").expect("SUPABASE_KEY is set");
    Supabase::new(&url, &key)
}

/// Different on every run, as the bucket keeps what it gets.
fn unique_bytes(size: usize) -> Vec<u8> {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_le_bytes();
    (0..size).map(|i| seed[i % 16] ^ (i % 251) as u8).collect()
}

async fn until<T>(what: &str, mut check: impl AsyncFnMut() -> Option<T>) -> T {
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if let Some(done) = check().await {
                return done;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting until {what}"))
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn the_bucket_keeps_a_blob_once_and_reads_its_size_from_the_front() {
    let supabase = supabase();
    // An encoding starts with the size of what it encodes; the bucket only
    // keeps the bytes.
    let mut encoded = 70_000u64.to_le_bytes().to_vec();
    encoded.extend(unique_bytes(70_320));
    let blob = BlobHash::of(&encoded);

    assert_eq!(supabase.size(&blob).await.unwrap(), None);
    assert_eq!(supabase.get(&blob, 1 << 20).await.unwrap(), Got::Missing);
    supabase.put(&blob, encoded.clone().into()).await.unwrap();
    // Again is fine, and changes nothing.
    supabase.put(&blob, vec![0; 16].into()).await.unwrap();

    assert_eq!(supabase.size(&blob).await.unwrap(), Some(70_000));
    let got = supabase.get(&blob, 1 << 20).await.unwrap();
    assert_eq!(got, Got::Encoded(encoded.into()));
    assert_eq!(
        supabase.get(&blob, 1000).await.unwrap(),
        Got::TooLarge(70_000)
    );

    // Longer than a blob of the size it says can be.
    let mut padded = 10u64.to_le_bytes().to_vec();
    padded.extend(unique_bytes(100_000));
    let blob = BlobHash::of(&padded);
    supabase.put(&blob, padded.into()).await.unwrap();
    assert!(supabase.get(&blob, 1 << 20).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a local Supabase"]
async fn supabase_answers_only_where_it_differs_from_the_device() {
    let martas_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let (marta, _) = open_list(martas_dir.path(), &martas, &martas).await;
    let items = marta.topic("items", "").await.unwrap();
    for text in ["pomes", "peres"] {
        items
            .publish("add-item", json!({ "text": text }), vec![])
            .await
            .unwrap();
    }
    marta.close_once_delivered(Duration::from_secs(10)).await;

    let supabase = supabase();
    let topic = Topic::from(*items.id().as_bytes());
    let ask = async |ours: Heights| {
        let asked = BTreeMap::from([(topic, ours)]);
        supabase.sync(&asked).await.unwrap().remove(&topic)
    };

    let whole = ask(Heights::new()).await.unwrap();
    let [(log, Some(height))] = whole.differing.into_iter().collect::<Vec<_>>()[..] else {
        panic!("Marta wrote one log there")
    };
    assert_eq!(whole.operations.len(), 2);
    assert_eq!(whole.operations[1].seq(), height);

    assert!(ask(Heights::from([(log, height)])).await.is_none());

    let behind = ask(Heights::from([(log, height - 1)])).await.unwrap();
    assert_eq!(behind.differing, BTreeMap::from([(log, Some(height))]));
    assert_eq!(behind.operations.len(), 1);

    let ahead = ask(Heights::from([(log, height + 3)])).await.unwrap();
    assert_eq!(ahead.differing, BTreeMap::from([(log, Some(height))]));
    assert!(ahead.operations.is_empty());

    let only_here = AuthorLog {
        author: Credentials::generate().verifying_key(),
        log_id: log.log_id,
    };
    let lacking = ask(Heights::from([(log, height), (only_here, 4)]))
        .await
        .unwrap();
    assert_eq!(lacking.differing, BTreeMap::from([(only_here, None)]));
    assert!(lacking.operations.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a local Supabase"]
async fn a_row_that_is_not_the_operation_of_its_place_is_left_out() {
    let martas_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let (marta, _) = open_list(martas_dir.path(), &martas, &martas).await;
    let items = marta.topic("items", "").await.unwrap();
    items
        .publish("add-item", json!({ "text": "pomes" }), vec![])
        .await
        .unwrap();
    marta.close_once_delivered(Duration::from_secs(10)).await;

    let supabase = supabase();
    let whole_topic = async |topic: Topic| {
        let asked = BTreeMap::from([(topic, Heights::new())]);
        supabase.sync(&asked).await.unwrap().remove(&topic).unwrap()
    };
    let martas_topic = Topic::from(*items.id().as_bytes());
    let written = whole_topic(martas_topic).await.operations.remove(0);
    let (log, seq) = (written.log(), written.seq());

    // Anyone stores anything: here Marta's operation one place above its
    // own, and at its own place bytes that are no operation.
    let someones_topic = Topic::from(*BlobHash::of(&unique_bytes(32)).as_bytes());
    let header = BASE64.encode(written.header_bytes());
    let stored = reqwest::Client::new()
        .post(format!(
            "{}/rest/v1/rpc/store_operations",
            std::env::var("SUPABASE_URL").unwrap()
        ))
        .header("apikey", std::env::var("SUPABASE_KEY").unwrap())
        .json(&json!({ "operations": { (someones_topic.to_hex()): [
            { "log": log.to_string(), "seq": seq, "header": BASE64.encode(b"no header"), "body": null },
            { "log": log.to_string(), "seq": seq + 1, "header": header, "body": null },
        ] } }))
        .send()
        .await
        .unwrap();
    assert!(stored.status().is_success());

    let synced = whole_topic(someones_topic).await;
    assert_eq!(synced.differing, BTreeMap::from([(log, Some(seq + 1))]));
    assert!(synced.operations.is_empty());
}

fn list_tool_of(author: Author) -> Arc<Tool> {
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
    let files = files
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    Arc::new(
        ToolBundle::new(files)
            .unwrap()
            .made_by(author, GenesisNonce::from([0; 16]))
            .compile()
            .unwrap(),
    )
}

/// The list `author` made, on the device with these credentials, kept in
/// step with Supabase. The author's device publishes its first version.
async fn open_list(
    dir: &Path,
    credentials: &Credentials,
    author: &Credentials,
) -> (ToolNode, Blobs) {
    let author = tool_node::author(&author.verifying_key());
    let tool = list_tool_of(author);
    let rules = tool.rules_hash();
    let blobs = Blobs::open(&dir.join("blobs")).await.unwrap();
    let (bundle, _kept) = blobs.put_bundle(tool.bundle()).await.unwrap();
    blobs.keep_running(tool.network_id(), bundle).await.unwrap();
    let node = ToolNode::open(ToolNodeConfig {
        tool,
        credentials: credentials.clone(),
        blobs: blobs.clone(),
        relays: Some(supabase().relays()),
        iroh_relay: None,
        dir: dir.to_path_buf(),
    })
    .await
    .unwrap();
    if node.author() == author {
        node.versions()
            .publish_version(bundle, rules, None)
            .await
            .unwrap();
    }
    (node, blobs)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a local Supabase"]
async fn devices_never_online_together_catch_up_through_supabase() {
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();

    let (marta, _) = open_list(martas_dir.path(), &martas, &martas).await;
    let items = marta.topic("items", "").await.unwrap();
    let picture = unique_bytes(300_000);
    let picture_hash = marta
        .store_blob(picture.clone(), "image/png", None)
        .await
        .unwrap();
    for (text, blobs) in [("pomes", vec![picture_hash]), ("peres", vec![])] {
        items
            .publish("add-item", json!({ "text": text }), blobs)
            .await
            .unwrap();
    }
    let author = marta.author();
    marta.close_once_delivered(Duration::from_secs(10)).await;

    let (joan, _) = open_list(joans_dir.path(), &Credentials::generate(), &martas).await;
    until("Joan can write", async || {
        joan.versions().can_write().unwrap().then_some(())
    })
    .await;
    let joans_items = joan.topic("items", "").await.unwrap();
    let texts = until("Marta's items arrive", async || {
        let texts: Vec<String> = joans_items
            .logs()
            .whole_logs()
            .unwrap()
            .into_iter()
            .filter(|log| log.author == author)
            .flat_map(|log| log.ops)
            .map(|op| op.written.payload["text"].as_str().unwrap().to_string())
            .collect();
        (texts.len() == 2).then_some(texts)
    })
    .await;
    assert_eq!(texts, ["pomes", "peres"]);
    let shown = until("the picture arrives", async || {
        joan.read_blob(&picture_hash).await.unwrap()
    })
    .await;
    assert_eq!(shown.bytes, picture);
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a local Supabase"]
async fn a_link_installs_a_bundle_from_the_bucket() {
    let martas_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let (marta, _) = open_list(martas_dir.path(), &martas, &martas).await;
    let bundle = marta.tool().bundle().hash();
    marta.blobs().upload_bundle(bundle).await.unwrap();
    marta.close().await;

    let elsewhere = tempfile::tempdir().unwrap();
    let blobs = Blobs::open(elsewhere.path()).await.unwrap();
    let fetched = tool_node::fetch_bundle_from_relay(&blobs, &supabase(), bundle)
        .await
        .unwrap();
    assert_eq!(fetched.hash(), bundle);
}

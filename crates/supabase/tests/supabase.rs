//! Against a local Supabase: `supabase start`, then
//! `SUPABASE_URL=http://127.0.0.1:54321 SUPABASE_KEY=<publishable key>
//! cargo test -p supabase -- --ignored`.

use std::{path::Path, sync::Arc, time::Duration};

use serde_json::json;
use supabase::Supabase;
use tool::{BlobHash, Tool, ToolBundle};
use tool_node::{BlobRelay, Blobs, Credentials, ToolNode};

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
    encoded.extend(unique_bytes(100_000));
    let blob = BlobHash::of(&encoded);

    assert_eq!(supabase.size(&blob).await.unwrap(), None);
    assert_eq!(supabase.get(&blob, 1 << 20).await.unwrap(), None);
    supabase.put(&blob, encoded.clone().into()).await.unwrap();
    // Again is fine, and changes nothing.
    supabase.put(&blob, vec![0; 16].into()).await.unwrap();

    assert_eq!(supabase.size(&blob).await.unwrap(), Some(70_000));
    let got = supabase.get(&blob, 1 << 20).await.unwrap().unwrap();
    assert_eq!(got.to_vec(), encoded);
    assert!(supabase.get(&blob, 1000).await.is_err());
}

fn list_tool_of(author: &str) -> Arc<Tool> {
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
            .made_by(author, &"00".repeat(16))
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
    let tool = list_tool_of(&author.verifying_key().to_hex());
    let rules = tool.rules_hash();
    let blobs = Blobs::open(&dir.join("blobs")).await.unwrap();
    let (bundle, _kept) = blobs.put_bundle(tool.bundle()).await.unwrap();
    blobs.keep_running(tool.network_id(), bundle).await.unwrap();
    let node = ToolNode::open(
        tool,
        credentials.clone(),
        blobs.clone(),
        Some(supabase().relays()),
        None,
        dir,
    )
    .await
    .unwrap();
    if node.author() == author.verifying_key().to_hex() {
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
        .blobs()
        .store(picture.clone(), "image/png", None)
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
            .unwrap()
            .into_iter()
            .filter(|log| log.author == author)
            .flat_map(|log| log.ops)
            .map(|op| op.payload["text"].as_str().unwrap().to_string())
            .collect();
        (texts.len() == 2).then_some(texts)
    })
    .await;
    assert_eq!(texts, ["pomes", "peres"]);
    let shown = until("the picture arrives", async || {
        joan.blobs().read(&picture_hash).await.unwrap()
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

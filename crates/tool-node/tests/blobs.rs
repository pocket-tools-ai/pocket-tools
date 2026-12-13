mod fixtures;

use std::time::Duration;

use fixtures::{open_list, until_writable};
use serde_json::json;
use tool::BlobHash;
use tool_node::{Credentials, ToolNode};

/// A mailbox server for the test, at the URL it gives.
async fn mailbox() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let db_path = dir.path().join("mailbox.redb");
    tokio::spawn(async move {
        let served = mailbox_server::spawn_server(
            db_path,
            listener,
            *dashchat_utils::NETWORK_ID,
            None,
            std::future::pending(),
        )
        .await;
        served.is_ok()
    });
    let http = reqwest::Client::new();
    for _ in 0..100 {
        if http.get(format!("{url}/health")).send().await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    (dir, url)
}

async fn until<T>(what: &str, mut check: impl AsyncFnMut() -> Option<T>) -> T {
    tokio::time::timeout(Duration::from_secs(60), async {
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

/// Not a real picture: its bytes are what matter.
fn picture() -> Vec<u8> {
    (0..200_000u32).flat_map(|n| n.to_le_bytes()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_named_by_an_operation_reaches_another_device_through_the_mailbox() {
    let (_mailbox, url) = mailbox().await;
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();

    let marta = open_list(martas_dir.path(), &martas, &martas).await;
    marta.connect_mailbox(&url).await;
    let items = marta.topic("items", "").await.unwrap();
    let picture_hash = marta.store_blob(picture(), "image/png").await.unwrap();
    assert_eq!(picture_hash, BlobHash::of(&picture()));
    let named = marta
        .publish(
            &items.id,
            "add-item",
            json!({ "text": "pomes", "picture": picture_hash }),
            vec![picture_hash],
        )
        .await
        .unwrap();
    // Marta is gone before Joan comes: only the mailbox has the picture.
    marta.close_once_delivered(Duration::from_secs(60)).await;

    let joan = open_list(joans_dir.path(), &Credentials::generate(), &martas).await;
    let mut arrived = joan.blobs_arrived();
    joan.connect_mailbox(&url).await;
    until_writable(&joan).await;
    joan.topic("items", "").await.unwrap();
    let op = until("the operation arrives", async || {
        let logs = joan.store().logs(&items.id).unwrap();
        logs.into_iter()
            .flat_map(|log| log.ops)
            .find(|op| op.hash == named)
    })
    .await;
    assert_eq!(op.blobs, vec![picture_hash]);

    let shown = until("the picture arrives", async || {
        joan.blob(&picture_hash).await.unwrap()
    })
    .await;
    assert_eq!(shown.bytes, picture());
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(1), arrived.recv())
            .await
            .unwrap()
            .unwrap(),
        picture_hash
    );
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_operation_can_only_name_blobs_on_the_device() {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node = open_list(dir.path(), &credentials, &credentials).await;
    let items = node.topic("items", "").await.unwrap();
    let nowhere = BlobHash::of(b"never stored");
    let refused = node
        .publish(
            &items.id,
            "add-item",
            json!({ "text": "pa" }),
            vec![nowhere],
        )
        .await;
    assert!(refused.is_err());

    let too_large = vec![0u8; tool_node::MAX_BLOB_BYTES as usize + 1];
    assert!(node.store_blob(too_large, "").await.is_err());
    node.close().await;
}

/// An endpoint of nobody's network, dialing the node directly.
async fn outsider() -> iroh::Endpoint {
    iroh::Endpoint::builder(iroh::endpoint::presets::Minimal)
        .bind()
        .await
        .unwrap()
}

fn alpn_in(network: &[u8; 32]) -> Vec<u8> {
    p2panda_core::Hash::digest([iroh_blobs::ALPN, network].concat())
        .as_bytes()
        .to_vec()
}

async fn size_from(node: &ToolNode, alpn: &[u8], hash: BlobHash) -> Result<u64, String> {
    let endpoint = outsider().await;
    let connection = endpoint
        .connect(node.endpoint_addr(), alpn)
        .await
        .map_err(|error| error.to_string())?;
    let hash = iroh_blobs::Hash::from_bytes(*hash.as_bytes());
    iroh_blobs::get::request::get_verified_size(&connection, &hash)
        .await
        .map(|(size, _)| size)
        .map_err(|error| error.to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_network_gets_blobs_and_only_those_operations_name() {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node = open_list(dir.path(), &credentials, &credentials).await;
    let items = node.topic("items", "").await.unwrap();
    let named = node.store_blob(picture(), "image/png").await.unwrap();
    node.publish(&items.id, "add-item", json!({ "text": "pa" }), vec![named])
        .await
        .unwrap();
    let unnamed = node.store_blob(b"not yet".to_vec(), "").await.unwrap();
    let network = *node.store().tool().network_id().as_bytes();

    let in_the_network = alpn_in(&network);
    assert_eq!(
        size_from(&node, &in_the_network, named).await,
        Ok(picture().len() as u64)
    );
    assert!(size_from(&node, &in_the_network, unnamed).await.is_err());
    // Anyone outside it does not even speak the tool's protocol.
    let elsewhere = alpn_in(&[7; 32]);
    assert!(size_from(&node, &elsewhere, named).await.is_err());
    assert!(size_from(&node, iroh_blobs::ALPN, named).await.is_err());
    node.close().await;
}

/// The list, written anew with another look.
fn restyled_list(previous: &tool::Tool) -> tool::Tool {
    let mut files = previous.files().clone();
    files.insert("style.css".to_string(), b"h1 { color: teal }".to_vec());
    tool::ToolBundle::new(files)
        .unwrap()
        .as_version_after(previous)
        .compile()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_version_brings_only_the_files_that_changed() {
    let (_mailbox, url) = mailbox().await;
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_list(martas_dir.path(), &martas, &martas).await;
    marta.connect_mailbox(&url).await;
    let first = marta.store().tool().clone();
    let first_bundle = first.bundle().hash();

    let joan = open_list(joans_dir.path(), &Credentials::generate(), &martas).await;
    joan.connect_mailbox(&url).await;
    until("Joan has the first version's bundle", async || {
        joan.blobs().read_bundle(first_bundle).await.unwrap()
    })
    .await;

    let mut arrived = joan.blobs_arrived();
    let next = restyled_list(&first);
    let (next_bundle, _kept) = marta.blobs().put_bundle(next.bundle()).await.unwrap();
    marta
        .publish_version(next_bundle, next.rules_hash(), None)
        .await
        .unwrap();
    let bundle = until("Joan has the new version's bundle", async || {
        joan.blobs().read_bundle(next_bundle).await.unwrap()
    })
    .await;
    assert_eq!(bundle.files()["style.css"], b"h1 { color: teal }");

    let mut fetched = Vec::new();
    while let Ok(hash) = arrived.try_recv() {
        fetched.push(hash);
    }
    fetched.sort();
    // The bundle's list and the one file that changed: its names, and every
    // other file, Joan had already.
    let mut changed = vec![
        tool::BlobHash::from(*next_bundle.as_bytes()),
        tool::BlobHash::of(b"h1 { color: teal }"),
    ];
    changed.sort();
    assert_eq!(fetched, changed);
    marta.close().await;
    joan.close().await;
}

/// Whether the mailbox at `url` holds the blob.
async fn mailbox_holds(url: &str, blob: BlobHash) -> bool {
    let stored: serde_json::Value = reqwest::get(format!("{url}/blobs/{blob}/stored"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    stored["stored"] == json!(true)
}

/// The blob, as whoever in the tool's network who asks the node for it gets
/// it.
async fn as_served(node: &ToolNode, blob: BlobHash) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let theirs = tool_node::Blobs::open(folder.path()).await.unwrap();
    let endpoint = outsider().await;
    let alpn = alpn_in(node.store().tool().network_id().as_bytes());
    let connection = endpoint.connect(node.endpoint_addr(), &alpn).await.unwrap();
    let hash = iroh_blobs::Hash::from_bytes(*blob.as_bytes());
    theirs
        .store()
        .remote()
        .fetch(connection, hash)
        .complete()
        .await
        .unwrap();
    theirs.read(blob).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_blob_in_a_private_topic_is_only_readable_by_its_members() {
    let (_mailbox, url) = mailbox().await;
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let martas = Credentials::generate();
    let marta = open_list(dirs[0].path(), &martas, &martas).await;
    let joan = open_list(dirs[1].path(), &Credentials::generate(), &martas).await;
    for node in [&marta, &joan] {
        node.connect_mailbox(&url).await;
    }
    until_writable(&joan).await;
    let secrets = marta.create_space("secrets").await.unwrap();
    let topic = &secrets.id;
    joan.join_space("secrets", *topic).await.unwrap();
    let joans_bundle = joan.key_bundle().await.unwrap();
    marta
        .add_member(topic, &joans_bundle, "read")
        .await
        .unwrap();

    let plain = marta.store_blob(picture(), "image/png").await.unwrap();
    let named = marta
        .publish(topic, "add-item", json!({ "text": "foto" }), vec![plain])
        .await
        .unwrap();
    let op = marta
        .store()
        .logs(topic)
        .unwrap()
        .into_iter()
        .flat_map(|log| log.ops)
        .find(|op| op.hash == named)
        .unwrap();
    // The operation names the encrypted blob.
    let [encrypted] = op.blobs[..] else {
        panic!("it names one blob: {:?}", op.blobs)
    };
    assert_ne!(encrypted, plain);
    let shown = marta.blob(&encrypted).await.unwrap().unwrap();
    assert_eq!(shown.bytes, picture());
    assert_eq!(shown.mime.as_deref(), Some("image/png"));

    // A member reads it.
    let joans = until("the picture reaches Joan", async || {
        joan.blob(&encrypted).await.ok().flatten()
    })
    .await;
    assert_eq!(joans.bytes, picture());

    // Anyone else in the network, and the mailbox, only ever get ciphertext.
    let served = as_served(&marta, encrypted).await;
    assert_ne!(served, picture());
    let whole = picture();
    let start = &whole[..64];
    assert!(!served.windows(64).any(|window| window == start));
    until("the mailbox holds the encrypted picture", async || {
        mailbox_holds(&url, encrypted).await.then_some(())
    })
    .await;
    assert!(!mailbox_holds(&url, plain).await);
    marta.close().await;
    joan.close().await;
}

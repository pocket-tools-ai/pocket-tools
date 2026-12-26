mod fixtures;

use std::{collections::HashSet, time::Duration};
use tool::testing::TestTool;

use fixtures::{open_list, open_list_through, set_device_blobs, until_writable};
use futures::TryStreamExt;
use iroh_blobs::format::collection::Collection;
use serde_json::json;
use tool::BlobHash;
use tool_node::{
    Access, Credentials, ToolNode,
    testing::{MemRelay, open_blobs_with_fast_gc, ops_in, until},
};

/// Not a real picture: its bytes are what matter.
fn picture() -> Vec<u8> {
    (0..200_000u32).flat_map(|n| n.to_le_bytes()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_named_by_an_operation_reaches_another_device_through_the_relay() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();

    let marta = open_list_through(martas_dir.path(), &martas, &martas, Some(relay.relays())).await;
    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();
    let picture_hash = marta
        .store_blob(picture(), "image/png", Some(items.id()))
        .await
        .unwrap();
    // In a topic in the open, the bytes are kept as they are.
    assert_eq!(picture_hash, BlobHash::of(&picture()));
    let named = items
        .publish(
            "add-item",
            json!({ "text": "pomes", "picture": picture_hash }),
            vec![picture_hash],
        )
        .await
        .unwrap();
    // Marta is gone before Joan comes: only the relay has the picture. She
    // did not leave before both the operation and the picture it names were
    // there.
    marta.close_once_delivered(Duration::from_secs(60)).await;
    // The tool's version, `main` moving to it, and the item.
    assert_eq!(relay.count_operations_of(&marta.author()), 3);
    assert!(relay.holds_blob(&picture_hash));

    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    let mut arrived = joan.blobs().arrived();
    until_writable(&joan).await;
    let joans_items = joan.subscribe_to_public_topic("items", "").await.unwrap();
    let op = until("the operation arrives", async || {
        ops_in(&joan, joans_items.id())
            .into_iter()
            .find(|op| op.hash == named)
    })
    .await;
    assert_eq!(op.written.blobs, vec![picture_hash]);

    let shown = until("the picture arrives", async || {
        joan.read_blob(&picture_hash).await.unwrap()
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

/// A relay that keeps no blobs: whatever is handed to it is lost.
struct NoBlobs;

#[async_trait::async_trait]
impl tool_relay::BlobRelay for NoBlobs {
    async fn get(&self, _: &BlobHash, _: u64) -> Result<tool_relay::RelayBlob, anyhow::Error> {
        Ok(tool_relay::RelayBlob::Missing)
    }

    async fn has(&self, _: &BlobHash) -> Result<bool, anyhow::Error> {
        Ok(false)
    }

    async fn put(&self, _: &BlobHash, _: bytes::Bytes) -> Result<(), anyhow::Error> {
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picture_the_relay_lacks_comes_from_whoever_wrote_in_the_topic() {
    let relay = MemRelay::default();
    let operations_only = || tool_node::Relays {
        operations: relay.relays().operations,
        blobs: std::sync::Arc::new(NoBlobs),
    };
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta =
        open_list_through(martas_dir.path(), &martas, &martas, Some(operations_only())).await;
    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();
    let picture_hash = marta
        .store_blob(picture(), "image/png", Some(items.id()))
        .await
        .unwrap();
    items
        .publish("add-item", json!({ "text": "pomes" }), vec![picture_hash])
        .await
        .unwrap();

    let joans = Credentials::generate();
    let joan = open_list_through(joans_dir.path(), &joans, &martas, Some(operations_only())).await;
    joan.add_peer_address(marta.endpoint_addr().await.unwrap())
        .await
        .unwrap();
    let mut arrived = joan.blobs().arrived();
    until_writable(&joan).await;
    joan.subscribe_to_public_topic("items", "").await.unwrap();
    let shown = until("the picture arrives", async || {
        joan.read_blob(&picture_hash).await.unwrap()
    })
    .await;
    assert_eq!(shown.bytes, picture());
    assert_eq!(arrived.recv().await.unwrap(), picture_hash);
    assert!(!relay.holds_blob(&picture_hash));
    marta.close().await;
    joan.close().await;
}

/// What a relay says of a blob's size is only its word: a device fetches
/// from whoever wrote in the topic all the same.
#[tokio::test(flavor = "multi_thread")]
async fn a_picture_squatted_on_at_the_relay_comes_from_whoever_wrote_in_the_topic() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_list_through(martas_dir.path(), &martas, &martas, Some(relay.relays())).await;
    let items = marta.subscribe_to_public_topic("items", "").await.unwrap();
    let picture_hash = BlobHash::of(&picture());
    let larger_than_any = (tool_store::MAX_BLOB_BYTES + 1).to_le_bytes().to_vec();
    relay.insert_blob_unchecked(picture_hash, larger_than_any.into());
    let stored = marta
        .store_blob(picture(), "image/png", Some(items.id()))
        .await
        .unwrap();
    assert_eq!(stored, picture_hash);
    items
        .publish("add-item", json!({ "text": "pomes" }), vec![picture_hash])
        .await
        .unwrap();

    let joans = Credentials::generate();
    let joan = open_list_through(joans_dir.path(), &joans, &martas, Some(relay.relays())).await;
    joan.add_peer_address(marta.endpoint_addr().await.unwrap())
        .await
        .unwrap();
    until_writable(&joan).await;
    joan.subscribe_to_public_topic("items", "").await.unwrap();
    let shown = until("the picture arrives", async || {
        joan.read_blob(&picture_hash).await.unwrap()
    })
    .await;
    assert_eq!(shown.bytes, picture());
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_operation_can_only_name_blobs_on_the_device() {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node = open_list(dir.path(), &credentials, &credentials).await;
    let items = node.subscribe_to_public_topic("items", "").await.unwrap();
    let nowhere = BlobHash::of(b"never stored");
    let refused = items
        .publish("add-item", json!({ "text": "pa" }), vec![nowhere])
        .await;
    assert!(refused.is_err());

    let too_large = vec![0u8; tool_store::MAX_BLOB_BYTES as usize + 1];
    assert!(node.store_blob(too_large, "", None).await.is_err());
    let nowhere = tool_node::TopicId::from([7; 32]);
    let for_no_topic = node.store_blob(b"pa".to_vec(), "", Some(nowhere));
    assert!(for_no_topic.await.is_err());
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
        .connect(node.endpoint_addr().await.unwrap(), alpn)
        .await
        .map_err(|error| error.to_string())?;
    let hash = iroh_blobs::Hash::from_bytes(*hash.as_bytes());
    iroh_blobs::get::request::get_verified_size(&connection, &hash)
        .await
        .map(|(size, _)| size)
        .map_err(|error| error.to_string())
}

/// Asks the node for the bundle as a list with everything it names, in one
/// request.
async fn whole_bundle_from(node: &ToolNode, alpn: &[u8], bundle: BlobHash) -> Result<(), String> {
    let folder = tempfile::tempdir().unwrap();
    let theirs = tool_node::Blobs::open(folder.path()).await.unwrap();
    let endpoint = outsider().await;
    let connection = endpoint
        .connect(node.endpoint_addr().await.unwrap(), alpn)
        .await
        .map_err(|error| error.to_string())?;
    let list =
        iroh_blobs::HashAndFormat::hash_seq(iroh_blobs::Hash::from_bytes(*bundle.as_bytes()));
    let fetching = theirs.store().remote().fetch(connection, list);
    fetching
        .complete()
        .await
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_network_gets_blobs_and_only_those_the_tool_needs() {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node = open_list(dir.path(), &credentials, &credentials).await;
    let items = node.subscribe_to_public_topic("items", "").await.unwrap();
    let named = node.store_blob(picture(), "image/png", None).await.unwrap();
    items
        .publish("add-item", json!({ "text": "pa" }), vec![named])
        .await
        .unwrap();
    let unnamed = node
        .store_blob(b"not yet".to_vec(), "", None)
        .await
        .unwrap();
    let network = *node.tool().id().as_bytes();

    let in_the_network = alpn_in(&network);
    assert_eq!(
        size_from(&node, &in_the_network, named).await,
        Ok(picture().len() as u64)
    );
    assert!(size_from(&node, &in_the_network, unnamed).await.is_err());
    // The newest version's bundle is needed too: its list, and the files
    // the list names. Asked as a list, though, a blob would bring along
    // whatever it names, so nothing is served that way.
    let bundle = BlobHash::from(*node.tool().bundle().hash().as_bytes());
    let icon = BlobHash::of(node.tool().icon().as_str().as_bytes());
    assert!(size_from(&node, &in_the_network, bundle).await.is_ok());
    assert!(size_from(&node, &in_the_network, icon).await.is_ok());
    assert!(
        whole_bundle_from(&node, &in_the_network, bundle)
            .await
            .is_err()
    );
    // Anyone outside it does not even speak the tool's protocol.
    let elsewhere = alpn_in(&[7; 32]);
    assert!(size_from(&node, &elsewhere, named).await.is_err());
    assert!(size_from(&node, iroh_blobs::ALPN, named).await.is_err());
    node.close().await;
}

/// The list, written anew with another look.
fn restyled_list(previous: &tool::Tool) -> tool::Tool {
    TestTool::from(previous.bundle())
        .ui("style.css", "h1 { color: teal }")
        .bundle()
        .as_version_after(previous)
        .compile()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_version_brings_only_the_files_that_changed() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_list_through(martas_dir.path(), &martas, &martas, Some(relay.relays())).await;
    let first = marta.tool().clone();
    let first_bundle = first.bundle().hash();

    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until("Joan has the first version's bundle", async || {
        joan.blobs()
            .blobs_of_every_tool()
            .read_bundle(first_bundle)
            .await
            .unwrap()
    })
    .await;

    let mut arrived = joan.blobs().arrived();
    let next = restyled_list(&first);
    let (next_bundle, _kept) = marta
        .blobs()
        .blobs_of_every_tool()
        .put_bundle(next.bundle())
        .await
        .unwrap();
    marta
        .versions()
        .publish_version_with_bundle(next_bundle, next.rules_hash())
        .await
        .unwrap();
    let bundle = until("Joan has the new version's bundle", async || {
        joan.blobs()
            .blobs_of_every_tool()
            .read_bundle(next_bundle)
            .await
            .unwrap()
    })
    .await;
    assert_eq!(bundle.ui_file("style.css").unwrap(), b"h1 { color: teal }");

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

#[tokio::test(flavor = "multi_thread")]
async fn a_change_request_brings_the_version_it_was_made_from() {
    let relay = MemRelay::default();
    let martas_dir = tempfile::tempdir().unwrap();
    let joans_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let blobs = open_blobs_with_fast_gc(&martas_dir.path().join("blobs")).await;
    set_device_blobs(martas_dir.path(), &blobs);
    let marta = open_list_through(martas_dir.path(), &martas, &martas, Some(relay.relays())).await;
    let first = marta.tool().clone();
    let first_bundle = first.bundle().hash();
    let joan = open_list_through(
        joans_dir.path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until_writable(&joan).await;
    let parent = joan.versions().list_versions().unwrap()[0].hash();

    // Marta moves on, and in time lets the first version's files go.
    let next = restyled_list(&first);
    let (next_bundle, kept) = blobs.put_bundle(next.bundle()).await.unwrap();
    marta
        .versions()
        .publish_version_with_bundle(next_bundle, next.rules_hash())
        .await
        .unwrap();
    blobs
        .keep_running_bundle(first.id(), next_bundle)
        .await
        .unwrap();
    drop(kept);
    let here = async |bundle| blobs.read_bundle(bundle).await.ok().flatten();
    until("Marta has let the first version go", async || {
        here(first_bundle).await.is_none().then_some(())
    })
    .await;

    // Joan, still on it, asks for a change.
    let mut files = first.bundle().files().clone();
    files.insert("ui/joan.css".to_string(), b"h1 { color: red }".to_vec());
    let edited = tool::ToolBundle::new(files).unwrap();
    let (asked, _kept) = joan
        .blobs()
        .blobs_of_every_tool()
        .put_bundle(&edited)
        .await
        .unwrap();
    joan.versions()
        .create_change_request_with_bundle(asked, first.rules_hash(), parent)
        .await
        .unwrap();
    until("Marta has both to compare", async || {
        here(asked).await.and(here(first_bundle).await)
    })
    .await;
    let requests = marta.versions().list_change_requests().unwrap();
    assert_eq!(requests[0].merge_base.bundle, first_bundle);

    // Once answered, only what was asked for stays.
    let declining = marta.versions().decline_change_request(requests[0].hash);
    declining.await.unwrap();
    until("Marta lets it go again", async || {
        here(first_bundle).await.is_none().then_some(())
    })
    .await;
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_that_lists_a_file_twice_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_list(dir.path(), &martas, &martas).await;
    let next = restyled_list(marta.tool());
    let blobs = marta.blobs().blobs_of_every_tool();
    let (bundle, _kept) = blobs.put_bundle(next.bundle()).await.unwrap();
    let listed = blobs.bundle_files(bundle).await.unwrap();

    // Two styles under one name: reading every file gives the last, which
    // is what is checked, and asking for one file gives the first.
    let other = blobs.put(b"h1 { color: red }".to_vec()).await.unwrap();
    let mut twice = Collection::default();
    twice.push("ui/style.css".to_string(), other.hash());
    for (name, hash) in listed {
        twice.push(name, hash);
    }
    let twice = twice.store(blobs.store()).await.unwrap();
    let twice = tool::BundleHash::from(*twice.hash().as_bytes());

    marta
        .versions()
        .publish_version_with_bundle(twice, next.rules_hash())
        .await
        .unwrap();
    let running = marta.tool().bundle().hash();
    let update = marta
        .versions()
        .check_newest_version(running)
        .await
        .unwrap();
    assert!(matches!(
        update,
        tool_node::NewestVersionCheck::Refused(tool_node::WhyVersionIsRefused::NotAsTheAppListsIt)
    ));
    marta.close().await;
}

/// The blob, as whoever in the tool's network who asks the node for it gets
/// it.
async fn as_served(node: &ToolNode, blob: BlobHash) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let theirs = tool_node::Blobs::open(folder.path()).await.unwrap();
    let endpoint = outsider().await;
    let alpn = alpn_in(node.tool().id().as_bytes());
    let connection = endpoint
        .connect(node.endpoint_addr().await.unwrap(), &alpn)
        .await
        .unwrap();
    let hash = iroh_blobs::Hash::from_bytes(*blob.as_bytes());
    theirs
        .store()
        .remote()
        .fetch(connection, hash)
        .complete()
        .await
        .unwrap();
    theirs.read(&blob).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_blob_in_a_private_topic_is_only_readable_by_its_members() {
    let relay = MemRelay::default();
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let martas = Credentials::generate();
    let marta = open_list_through(dirs[0].path(), &martas, &martas, Some(relay.relays())).await;
    let joan = open_list_through(
        dirs[1].path(),
        &Credentials::generate(),
        &martas,
        Some(relay.relays()),
    )
    .await;
    until_writable(&joan).await;
    let secrets = marta.create_private_topic("secrets").await.unwrap();
    joan.join_private_topic("secrets", secrets.id())
        .await
        .unwrap();
    let joans_bundle = joan.key_bundle().await.unwrap();
    secrets
        .add_member(&joans_bundle, Access::Read)
        .await
        .unwrap();

    // Stored for the private topic, the picture is encrypted to it: its
    // hash is that of what travels, and what the operation names.
    let encrypted = marta
        .store_blob(picture(), "image/png", Some(secrets.id()))
        .await
        .unwrap();
    let plain = BlobHash::of(&picture());
    assert_ne!(encrypted, plain);
    assert!(!marta.blobs().blobs_of_every_tool().has(plain).await);
    let named = secrets
        .publish("add-item", json!({ "text": "foto" }), vec![encrypted])
        .await
        .unwrap();
    let op = ops_in(&marta, secrets.id())
        .into_iter()
        .find(|op| op.hash == named)
        .unwrap();
    assert_eq!(op.written.blobs, vec![encrypted]);
    let shown = marta.read_blob(&encrypted).await.unwrap().unwrap();
    assert_eq!(shown.bytes, picture());
    assert_eq!(shown.mime.as_deref(), Some("image/png"));

    // A member reads it.
    let joans = until("the picture reaches Joan", async || {
        joan.read_blob(&encrypted).await.ok().flatten()
    })
    .await;
    assert_eq!(joans.bytes, picture());

    // Anyone else in the network, and the relay, only ever get ciphertext.
    let served = as_served(&marta, encrypted).await;
    assert_ne!(served, picture());
    let whole = picture();
    let start = &whole[..64];
    assert!(!served.windows(64).any(|window| window == start));
    until("the relay holds the encrypted picture", async || {
        relay.holds_blob(&encrypted).then_some(())
    })
    .await;
    assert!(!relay.holds_blob(&plain));
    assert!(
        relay
            .blob_encodings()
            .iter()
            .all(|encoded| !encoded.windows(64).any(|window| window == start))
    );
    marta.close().await;
    joan.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_operation_in_a_private_topic_only_names_blobs_stored_for_it() {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node = open_list(dir.path(), &credentials, &credentials).await;
    let secrets = node.create_private_topic("secrets").await.unwrap();
    let others = node.create_private_topic("secrets").await.unwrap();
    let items = node.subscribe_to_public_topic("items", "").await.unwrap();
    let in_secrets = async |blob: BlobHash| {
        secrets
            .publish("add-item", json!({ "text": "foto" }), vec![blob])
            .await
    };

    // Stored for no topic, or for one in the open, the picture is not
    // encrypted: naming it here would hand it to everyone.
    let plain = node.store_blob(picture(), "image/png", None).await.unwrap();
    let refused = in_secrets(plain).await.unwrap_err().to_string();
    assert!(refused.contains("was not stored for this private topic"));
    assert!(refused.contains("storeBlob(bytes, mime, { topic })"));
    let for_items = node.store_blob(picture(), "image/png", Some(items.id()));
    assert_eq!(for_items.await.unwrap(), plain);
    assert!(in_secrets(plain).await.is_err());

    // Encrypted for another private topic, nobody here could read it.
    let for_others = node.store_blob(picture(), "image/png", Some(others.id()));
    let for_others = for_others.await.unwrap();
    assert!(in_secrets(for_others).await.is_err());
    assert!(ops_in(&node, secrets.id()).is_empty());

    let for_secrets = node.store_blob(picture(), "image/png", Some(secrets.id()));
    let for_secrets = for_secrets.await.unwrap();
    assert_ne!(for_secrets, for_others);
    in_secrets(for_secrets).await.unwrap();
    node.close().await;
}

/// The blobs the node keeps for its tool, whatever else keeps them.
async fn kept_for_the_tool(node: &ToolNode) -> HashSet<BlobHash> {
    let tags = node.blobs().blobs_of_every_tool().store().tags();
    let prefix = format!("tool/{}/needed/", node.tool().id());
    let kept: Vec<_> = tags
        .list_prefix(prefix)
        .await
        .unwrap()
        .try_collect()
        .await
        .unwrap();
    kept.into_iter()
        .map(|kept| BlobHash::from(*kept.hash.as_bytes()))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_earlier_versions_bundle_is_let_go_when_a_newer_one_arrives() {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node = open_list(dir.path(), &credentials, &credentials).await;
    let alpn = alpn_in(node.tool().id().as_bytes());
    let first = node.tool().clone();
    let first_list = BlobHash::from(*first.bundle().hash().as_bytes());
    let icon = BlobHash::of(first.icon().as_str().as_bytes());
    until("the first version's bundle is kept", async || {
        let kept = kept_for_the_tool(&node).await;
        (kept.contains(&first_list) && kept.contains(&icon)).then_some(())
    })
    .await;
    assert!(size_from(&node, &alpn, first_list).await.is_ok());

    let next = restyled_list(&first);
    let (next_bundle, _kept) = node
        .blobs()
        .blobs_of_every_tool()
        .put_bundle(next.bundle())
        .await
        .unwrap();
    node.versions()
        .publish_version_with_bundle(next_bundle, next.rules_hash())
        .await
        .unwrap();
    let next_list = BlobHash::from(*next_bundle.as_bytes());
    let style = BlobHash::of(b"h1 { color: teal }");
    // Only the newest version's bundle is needed: the earlier one's list is
    // no longer kept or served, and the files both have still are.
    until("only the new version's bundle is kept", async || {
        let kept = kept_for_the_tool(&node).await;
        (kept.contains(&next_list) && !kept.contains(&first_list)).then_some(kept)
    })
    .await;
    let kept = kept_for_the_tool(&node).await;
    assert!(kept.contains(&style) && kept.contains(&icon));
    assert!(size_from(&node, &alpn, next_list).await.is_ok());
    assert!(size_from(&node, &alpn, style).await.is_ok());
    assert!(size_from(&node, &alpn, first_list).await.is_err());
    // The app keeps the bundle the tool runs, which is not the node's to
    // let go of.
    let running = node
        .blobs()
        .blobs_of_every_tool()
        .read_bundle(first.bundle().hash());
    assert!(running.await.unwrap().is_some());
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_the_relay_holds_under_another_hash_is_refused() {
    use tool_relay::{BlobRelay, RelayBlob};
    let relay = MemRelay::default();
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node =
        open_list_through(dir.path(), &credentials, &credentials, Some(relay.relays())).await;
    let bundle = node.tool().bundle().hash();
    node.blobs().upload_bundle(bundle).await.unwrap();
    node.close().await;
    let real = BlobHash::from(*bundle.as_bytes());
    let RelayBlob::Encoded(encoded) = relay.get(&real, tool_store::MAX_BLOB_BYTES).await.unwrap()
    else {
        panic!("the relay holds the bundle")
    };
    let claimed = BlobHash::of(b"something else");
    relay.insert_blob_unchecked(claimed, encoded);

    let elsewhere = tempfile::tempdir().unwrap();
    let blobs = tool_node::Blobs::open(elsewhere.path()).await.unwrap();
    let refused = tool_node::fetch_bundle_from_relay(
        &blobs,
        &relay,
        tool::BundleHash::from(*claimed.as_bytes()),
    )
    .await;
    assert!(refused.is_err());
    assert!(!blobs.has(claimed).await);
    assert!(
        tool_node::fetch_bundle_from_relay(&blobs, &relay, bundle)
            .await
            .is_ok()
    );
}

/// A relay that counts the blobs it is sent, and leaves the first one sent
/// without an answer and unkept, if asked to: as Supabase's gateway does
/// over a connection another upload of the same blob left in a bad state.
#[derive(Clone, Default)]
struct Watched {
    relay: MemRelay,
    sent: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    first_never_answered: bool,
}

impl Watched {
    fn relays(&self) -> tool_node::Relays {
        tool_node::Relays {
            operations: self.relay.relays().operations,
            blobs: std::sync::Arc::new(self.clone()),
        }
    }

    fn sent(&self) -> usize {
        self.sent.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[async_trait::async_trait]
impl tool_relay::BlobRelay for Watched {
    async fn get(&self, blob: &BlobHash, max_size: u64) -> anyhow::Result<tool_relay::RelayBlob> {
        self.relay.get(blob, max_size).await
    }

    async fn has(&self, blob: &BlobHash) -> anyhow::Result<bool> {
        self.relay.has(blob).await
    }

    async fn put(&self, blob: &BlobHash, encoded: bytes::Bytes) -> anyhow::Result<()> {
        let earlier = self.sent.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self.first_never_answered && earlier == 0 {
            std::future::pending::<()>().await;
        }
        self.relay.put(blob, encoded).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_opened_again_sends_the_relay_nothing_it_keeps() {
    let relay = Watched::default();
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node =
        open_list_through(dir.path(), &credentials, &credentials, Some(relay.relays())).await;
    let bundle = node.tool().bundle().hash();
    node.blobs().upload_bundle(bundle).await.unwrap();
    node.close().await;
    let sent = relay.sent();
    assert!(sent > 0);

    let again =
        open_list_through(dir.path(), &credentials, &credentials, Some(relay.relays())).await;
    again.blobs().upload_bundle(bundle).await.unwrap();
    assert_eq!(relay.sent(), sent);
    again.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upload_the_relay_never_answers_is_sent_again() {
    let relay = Watched {
        first_never_answered: true,
        ..Watched::default()
    };
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let node =
        open_list_through(dir.path(), &credentials, &credentials, Some(relay.relays())).await;
    let bundle = node.tool().bundle().hash();
    tokio::time::timeout(Duration::from_secs(30), node.blobs().upload_bundle(bundle))
        .await
        .expect("sharing does not wait on the upload left unanswered")
        .unwrap();
    assert!(relay.relay.holds_blob(&BlobHash::from(*bundle.as_bytes())));
    node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_reads_none_of_the_devices_other_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let marta = open_list(dir.path(), &martas, &martas).await;
    // As another tool on the device would have kept it.
    let _kept = marta
        .blobs()
        .blobs_of_every_tool()
        .put(picture())
        .await
        .unwrap();
    let elsewhere = BlobHash::of(&picture());
    assert!(marta.read_blob(&elsewhere).await.unwrap().is_none());
    let own = marta
        .store_blob(picture(), "image/png", None)
        .await
        .unwrap();
    assert_eq!(own, elsewhere);
    assert!(marta.read_blob(&own).await.unwrap().is_some());
    marta.close().await;
}

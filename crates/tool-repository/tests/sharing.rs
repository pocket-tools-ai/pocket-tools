use std::{collections::BTreeMap, sync::Arc, time::Duration};

use iroh::{Endpoint, endpoint::presets, protocol::Router};
use iroh_blobs::{ALPN, BlobsProtocol, Hash};
use tool::ToolBundle;
use tool_repository::{AddError, PeerLimits, Policy, ToolRepository, client, provider_events};

fn zip(validate: &str) -> bytes::Bytes {
    let files = BTreeMap::from([
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("README.md", "# An eina de butxaca"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        ("topics/items/ops/add-item/validate.js", validate),
    ]);
    let bundle = ToolBundle::new(
        files
            .into_iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect(),
    )
    .unwrap();
    bundle.to_zip().unwrap().into()
}

const SOUND: &str = "export function validate(op) { return typeof op.payload.text === 'string'; }";

async fn node(dir: &std::path::Path) -> (Arc<ToolRepository>, Endpoint, Router) {
    let repository = ToolRepository::open(dir, Policy::default()).await.unwrap();
    let endpoint = Endpoint::builder(presets::Minimal).bind().await.unwrap();
    let blobs = BlobsProtocol::new(
        repository.blobs(),
        Some(provider_events(repository.clone(), PeerLimits::default())),
    );
    let router = Router::builder(endpoint.clone())
        .accept(ALPN, blobs)
        .spawn();
    (repository, endpoint, router)
}

async fn eventually(mut done: impl FnMut() -> bool) {
    for _ in 0..100 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("did not happen in time");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_pushed_to_a_node_is_kept_and_served_to_others() {
    let dirs = [(); 3].map(|_| tempfile::tempdir().unwrap());
    let (server, server_endpoint, _server_router) = node(dirs[0].path()).await;
    let (phone, phone_endpoint, _phone_router) = node(dirs[1].path()).await;
    let (friend, friend_endpoint, _friend_router) = node(dirs[2].path()).await;

    let shared = phone.add(zip(SOUND)).await.unwrap();
    let hash: Hash = shared.tool.hash.parse().unwrap();
    client::push(&phone_endpoint, phone.blobs(), server_endpoint.addr(), hash)
        .await
        .unwrap();
    eventually(|| server.stored(&shared.tool.hash).unwrap().is_some()).await;

    let fetched = client::fetch(
        &friend_endpoint,
        friend.blobs(),
        server_endpoint.addr(),
        hash,
    )
    .await
    .unwrap();
    assert_eq!(fetched, zip(SOUND));
    eventually(|| server.downloads(&shared.tool.hash).unwrap() == 1).await;
    assert!(friend.add(fetched).await.unwrap().new);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_serves_only_tools_that_passed_its_checks() {
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let (server, server_endpoint, _server_router) = node(dirs[0].path()).await;
    let (phone, phone_endpoint, _phone_router) = node(dirs[1].path()).await;

    let broken = zip("export function validate(op) { return true }}");
    assert!(matches!(
        server.add(broken.clone()).await,
        Err(AddError::Refused(_))
    ));

    let hash = phone.blobs().add_bytes(broken).await.unwrap().hash;
    client::push(&phone_endpoint, phone.blobs(), server_endpoint.addr(), hash)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(server.stored(&hash.to_hex()).unwrap(), None);
    assert!(
        client::fetch(
            &phone_endpoint,
            phone.blobs(),
            server_endpoint.addr(),
            Hash::new(b"nothing")
        )
        .await
        .is_err()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn too_large_tools_are_refused_before_any_check() {
    let dir = tempfile::tempdir().unwrap();
    let policy = Policy {
        max_tool_bytes: 10,
        ..Policy::default()
    };
    let repository = ToolRepository::open(dir.path(), policy).await.unwrap();
    assert!(matches!(
        repository.add(zip(SOUND)).await,
        Err(AddError::TooLarge { .. })
    ));
}

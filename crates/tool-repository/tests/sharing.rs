use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use iroh::{Endpoint, endpoint::presets, protocol::Router};
use iroh_blobs::{ALPN, BlobsProtocol, Hash};
use tool::ToolBundle;
use tool_repository::{
    AddError, Event, PeerLimits, Policy, ToolRepository, client, provider_events,
};

type Events = Arc<Mutex<Vec<Event>>>;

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

fn server() -> Policy {
    Policy {
        accept_pushes: true,
        ..Policy::default()
    }
}

async fn node(
    dir: &std::path::Path,
    policy: Policy,
) -> (Arc<ToolRepository>, Events, Endpoint, Router) {
    let repository = ToolRepository::open(dir, policy).await.unwrap();
    let events = Events::default();
    let heard = events.clone();
    let mut subscription = repository.subscribe();
    tokio::spawn(async move {
        while let Ok(event) = subscription.recv().await {
            heard.lock().unwrap().push(event);
        }
    });
    let endpoint = Endpoint::builder(presets::Minimal).bind().await.unwrap();
    let blobs = BlobsProtocol::new(
        repository.blobs(),
        Some(provider_events(repository.clone(), PeerLimits::default())),
    );
    let router = Router::builder(endpoint.clone())
        .accept(ALPN, blobs)
        .spawn();
    (repository, events, endpoint, router)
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
    let (_server, heard, server_endpoint, _server_router) = node(dirs[0].path(), server()).await;
    let (phone, _, phone_endpoint, _phone_router) = node(dirs[1].path(), Policy::default()).await;
    let (friend, _, friend_endpoint, _friend_router) =
        node(dirs[2].path(), Policy::default()).await;

    let shared = phone.add(zip(SOUND)).await.unwrap();
    let hash: Hash = shared.hash.parse().unwrap();
    client::push(&phone_endpoint, phone.blobs(), server_endpoint.addr(), hash)
        .await
        .unwrap();
    eventually(|| {
        heard
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, Event::Kept { hash, .. } if *hash == shared.hash))
    })
    .await;

    let fetched = client::fetch(
        &friend_endpoint,
        friend.blobs(),
        server_endpoint.addr(),
        hash,
    )
    .await
    .unwrap();
    assert_eq!(fetched, zip(SOUND));
    eventually(|| {
        heard.lock().unwrap().contains(&Event::Fetched {
            hash: shared.hash.clone(),
        })
    })
    .await;
    assert!(friend.add(fetched).await.unwrap().new);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_node_serves_only_tools_that_passed_its_checks() {
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let (server, _, server_endpoint, _server_router) = node(dirs[0].path(), server()).await;
    let (phone, _, phone_endpoint, _phone_router) = node(dirs[1].path(), Policy::default()).await;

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
    assert!(!server.is_kept(&hash.to_hex()).await.unwrap());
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

#[tokio::test(flavor = "multi_thread")]
async fn a_phone_keeps_nothing_pushed_to_it() {
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let (phone, _, phone_endpoint, _phone_router) = node(dirs[0].path(), Policy::default()).await;
    let (friend, _, friend_endpoint, _friend_router) =
        node(dirs[1].path(), Policy::default()).await;

    let shared = friend.add(zip(SOUND)).await.unwrap();
    let hash: Hash = shared.hash.parse().unwrap();
    assert!(
        client::push(
            &friend_endpoint,
            friend.blobs(),
            phone_endpoint.addr(),
            hash
        )
        .await
        .is_err()
    );
    assert!(!phone.is_kept(&shared.hash).await.unwrap());
}

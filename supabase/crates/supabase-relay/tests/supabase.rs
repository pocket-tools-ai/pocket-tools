//! Against a local Supabase: `supabase start`, then
//! `SUPABASE_URL=http://127.0.0.1:54321 SUPABASE_KEY=<publishable key>
//! cargo nextest run -p supabase-relay --run-ignored ignored-only`.

use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::Arc,
    time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use iroh_blobs::protocol::ChunkRanges;
use p2panda::{
    SigningKey, Topic,
    operation::{Extensions, Header, Operation},
};
use p2panda_core::Body;
use reqwest::StatusCode;
use serde_json::json;
use supabase_relay::{BlobRefusal, Supabase, SupabaseError};
use tool::{
    Author, BlobHash, BundleHash, GenesisNonce, InviteCode, NetworkId, Tool, TopicId,
    testing::TestTool,
};
use tool_node::{
    Blobs, Credentials, ToolNode,
    testing::{open_node_of_installed_tool, ops_in, until},
};
use tool_relay::{
    AuthorLog, BlobRelay, ChangeNumber, Changes, InviteLinks, InvitedTool, LinkedTool,
    OperationRelay, Refusal, RefusedLog, RelayBlob, SeqNum, Wanted, testing::log_of,
};

fn supabase_as(credentials: Credentials) -> Supabase {
    let url = std::env::var("SUPABASE_URL").expect("SUPABASE_URL is set");
    let key = std::env::var("SUPABASE_KEY").expect("SUPABASE_KEY is set");
    Supabase::new(&url, &key, credentials)
}

/// Each test has a client of its own, since its connections live in that test's runtime.
fn supabase() -> Supabase {
    static DEVICE: std::sync::OnceLock<Credentials> = std::sync::OnceLock::new();
    supabase_as(DEVICE.get_or_init(Credentials::generate).clone())
}

fn network() -> NetworkId {
    NetworkId::from([7; 32])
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

async fn encoded(bytes: Vec<u8>) -> (BlobHash, Vec<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let blobs = Blobs::open(dir.path()).await.unwrap();
    let kept = blobs.put(bytes).await.unwrap();
    let encoding = blobs
        .store()
        .export_bao(kept.hash(), ChunkRanges::all())
        .bao_to_vec()
        .await
        .unwrap();
    (BlobHash::from(*kept.hash().as_bytes()), encoding)
}

async fn post_bypassing_the_client(path: &str, body: reqwest::Body) -> reqwest::Response {
    let token = supabase().access_token().await.unwrap();
    reqwest::Client::new()
        .post(format!("{}/{path}", std::env::var("SUPABASE_URL").unwrap()))
        .header("apikey", std::env::var("SUPABASE_KEY").unwrap())
        .bearer_auth(token)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .await
        .unwrap()
}

async fn post_json_bypassing_the_client(path: &str, body: serde_json::Value) -> reqwest::Response {
    post_bypassing_the_client(path, body.to_string().into()).await
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn the_bucket_keeps_a_blob_only_under_its_own_hash() {
    let supabase = supabase();
    let (blob, encoding) = encoded(unique_bytes(70_000)).await;

    assert_eq!(
        supabase.get(&blob, 1 << 20).await.unwrap(),
        RelayBlob::Missing
    );
    assert!(!supabase.has(&blob).await.unwrap());
    supabase.put(&blob, encoding.clone().into()).await.unwrap();
    assert!(supabase.has(&blob).await.unwrap());
    supabase.put(&blob, encoding.clone().into()).await.unwrap();
    let got = supabase.get(&blob, 1 << 20).await.unwrap();
    assert_eq!(got, RelayBlob::Encoded(encoding.clone().into()));
    assert_eq!(
        supabase.get(&blob, 1000).await.unwrap(),
        RelayBlob::TooLarge(70_000)
    );

    let (squatted, _) = encoded(unique_bytes(1000)).await;
    let refused = supabase.put(&squatted, encoding.into()).await.unwrap_err();
    assert!(matches!(
        refused.downcast::<SupabaseError>(),
        Ok(SupabaseError::BlobRefused(BlobRefusal::NotItsHash))
    ));
    assert_eq!(
        supabase.get(&squatted, 1 << 20).await.unwrap(),
        RelayBlob::Missing
    );
}

/// Storage refuses a large blob it keeps before reading all of it, and the gateway then hangs the
/// next request on that connection for a minute.
#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn storing_a_large_blob_again_holds_up_nothing() {
    let supabase = supabase();
    let (large, large_encoding) = encoded(unique_bytes(800_000)).await;
    supabase
        .put(&large, large_encoding.clone().into())
        .await
        .unwrap();
    for _ in 0..3 {
        let (next, next_encoding) = encoded(unique_bytes(1000)).await;
        let again = post_bypassing_the_client(
            &format!("functions/v1/store-blob/{large}"),
            large_encoding.clone().into(),
        )
        .await;
        assert_eq!(again.status(), StatusCode::NO_CONTENT);
        tokio::time::timeout(
            Duration::from_secs(5),
            supabase.put(&next, next_encoding.into()),
        )
        .await
        .expect("the next blob is stored without waiting")
        .unwrap();
    }
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn a_device_stores_a_blob_only_through_the_function() {
    let (blob, encoding) = encoded(unique_bytes(1000)).await;
    let answer = reqwest::Client::new()
        .post(format!(
            "{}/storage/v1/object/blobs/{blob}",
            std::env::var("SUPABASE_URL").unwrap()
        ))
        .header("apikey", std::env::var("SUPABASE_KEY").unwrap())
        .header("Content-Type", "application/octet-stream")
        .body(encoding)
        .send()
        .await
        .unwrap();
    assert!(!answer.status().is_success(), "{answer:?}");
    assert_eq!(
        supabase().get(&blob, 1 << 20).await.unwrap(),
        RelayBlob::Missing
    );
}

async fn held(topic: Topic) -> Option<Changes> {
    let since = BTreeMap::from([(topic, ChangeNumber::default())]);
    supabase().changes(&since).await.unwrap().remove(&topic)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a local Supabase"]
async fn supabase_answers_only_what_changed_since_the_device_last_asked() {
    let martas_dir = tempfile::tempdir().unwrap();
    let martas = Credentials::generate();
    let (marta, _) = open_list(martas_dir.path(), &martas, &martas).await;
    let items = marta.subscribe_to_open_topic("items", "").await.unwrap();
    for text in ["pomes", "peres"] {
        items
            .publish("add-item", json!({ "text": text }), vec![])
            .await
            .unwrap();
    }
    marta.close_once_delivered(Duration::from_secs(10)).await;

    let supabase = supabase();
    let topic = Topic::from(*items.id().as_bytes());
    let whole = held(topic).await.unwrap();
    let [(log, height)] = whole.heights.into_iter().collect::<Vec<_>>()[..] else {
        panic!("Marta wrote one log there")
    };
    assert_eq!(height, 1);
    let since = BTreeMap::from([(topic, whole.last)]);
    assert!(supabase.changes(&since).await.unwrap().is_empty());

    let ask = async |from: Option<SeqNum>| {
        let wanted = Wanted::from([(topic, BTreeMap::from([(log, from)]))]);
        let mut operations = supabase.operations(&wanted).await.unwrap();
        operations.remove(&topic).unwrap_or_default()
    };
    assert_eq!(ask(None).await.len(), 2);
    let above = ask(Some(0)).await;
    assert_eq!(above.len(), 1);
    assert_eq!(tool_relay::seq_num_of(&above[0]), 1);
    assert!(ask(Some(1)).await.is_empty());
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn a_log_not_signed_by_its_author_is_refused_and_the_others_kept() {
    let supabase = supabase();
    let topic = Topic::random();
    let marta = SigningKey::generate();
    let martas = log_of(&marta, topic, 2);
    let peres = log_of(&SigningKey::generate(), topic, 1);

    let mut forged = log_of(&SigningKey::generate(), topic, 1).remove(0);
    forged.header.verifying_key = marta.verifying_key();
    let refused = supabase
        .store(
            &network(),
            BTreeMap::from([(topic, vec![martas[0].clone(), forged, peres[0].clone()])]),
        )
        .await
        .unwrap();
    assert_eq!(
        refused,
        [RefusedLog {
            topic,
            log: tool_relay::author_log_of(&martas[0]),
            refusal: Refusal::NotSigned { seq: 0 }
        }]
    );
    let kept = held(topic).await.unwrap();
    assert_eq!(
        kept.heights,
        BTreeMap::from([
            (tool_relay::author_log_of(&martas[0]), 0),
            (tool_relay::author_log_of(&peres[0]), 0)
        ])
    );

    let another_body =
        Operation::from_parts(martas[1].header.clone(), Some(Body::from_bytes(b"junk")));
    let refused = supabase
        .store(&network(), BTreeMap::from([(topic, vec![another_body])]))
        .await
        .unwrap();
    assert_eq!(refused[0].refusal, Refusal::NotItsBody { seq: 1 });

    let mut tampered = martas[0].header.encode();
    let last = tampered.len() - 1;
    tampered[last] ^= 1;
    let answer = post_json_bypassing_the_client(
        "functions/v1/store-operations",
        json!({ "network": network().to_string(), "operations": { topic.to_hex(): [
            { "header": BASE64.encode(&tampered), "body": null },
        ] } }),
    )
    .await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert!(answer.text().await.unwrap().contains("not-signed"));

    let unreadable = &martas[0].header.encode()[..8];
    let answer = post_json_bypassing_the_client(
        "functions/v1/store-operations",
        json!({ "network": network().to_string(), "operations": { topic.to_hex(): [
            { "header": BASE64.encode(unreadable), "body": null },
        ] } }),
    )
    .await;
    assert_eq!(answer.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn an_operation_of_another_topic_is_refused() {
    let supabase = supabase();
    let (written_in, replayed_in) = (Topic::random(), Topic::random());
    let log = log_of(&SigningKey::generate(), written_in, 1);
    let refused = supabase
        .store(&network(), BTreeMap::from([(replayed_in, log.clone())]))
        .await
        .unwrap();
    assert_eq!(
        refused,
        [RefusedLog {
            topic: replayed_in,
            log: tool_relay::author_log_of(&log[0]),
            refusal: Refusal::NotOfTopic { seq: 0 }
        }]
    );
    assert!(held(replayed_in).await.is_none());
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn an_operation_is_kept_where_its_header_says() {
    let topic = Topic::random();
    let marta = SigningKey::generate();
    let first = log_of(&marta, topic, 1).remove(0);
    let elsewhere = AuthorLog {
        author: SigningKey::generate().verifying_key(),
        log_id: tool_relay::author_log_of(&first).log_id,
    };
    let answer = post_json_bypassing_the_client(
        "functions/v1/store-operations",
        json!({ "network": network().to_string(), "operations": { topic.to_hex(): [{
            "log": elsewhere.to_string(),
            "seq": 7,
            "header": BASE64.encode(first.header.encode()),
            "body": first.body.as_ref().map(|body| BASE64.encode(body.as_bytes())),
        }] } }),
    )
    .await;
    assert!(answer.status().is_success(), "{answer:?}");

    let kept = held(topic).await.unwrap();
    assert_eq!(
        kept.heights,
        BTreeMap::from([(tool_relay::author_log_of(&first), 0)])
    );
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn a_log_is_kept_without_gaps_or_forks() {
    let supabase = supabase();
    let topic = Topic::random();
    let marta = SigningKey::generate();
    let log = log_of(&marta, topic, 4);
    let store = async |operations: Vec<Operation>| {
        supabase
            .store(&network(), BTreeMap::from([(topic, operations)]))
            .await
            .unwrap()
    };
    let refusal = |refusal| RefusedLog {
        topic,
        log: tool_relay::author_log_of(&log[0]),
        refusal,
    };

    assert!(store(vec![log[0].clone()]).await.is_empty());
    assert_eq!(
        store(vec![log[2].clone()]).await,
        [refusal(Refusal::NotNext { seq: 2, next: 1 })]
    );
    assert_eq!(
        store(vec![log[1].clone(), log[3].clone()]).await,
        [refusal(Refusal::NotNext { seq: 3, next: 2 })]
    );
    assert!(store(log[..3].to_vec()).await.is_empty());
    assert_eq!(
        held(topic).await.unwrap().heights[&tool_relay::author_log_of(&log[0])],
        2
    );

    let body = b"peres".to_vec();
    let fork = Header::builder()
        .body(&body)
        .chain(2, log[1].hash)
        .build(&marta, Extensions::from_topic(topic));
    let fork = Operation::from_parts(fork, Some(Body::from_bytes(&body)));
    let after_fork = Header::builder()
        .body(&body)
        .chain(3, fork.hash)
        .build(&marta, Extensions::from_topic(topic));
    let after_fork = Operation::from_parts(after_fork, Some(Body::from_bytes(&body)));
    assert_eq!(
        store(vec![fork, after_fork]).await,
        [refusal(Refusal::NotLinked { seq: 3 })]
    );
    assert_eq!(
        held(topic).await.unwrap().heights[&tool_relay::author_log_of(&log[0])],
        2
    );
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn a_device_stores_operations_only_through_the_function() {
    let topic = Topic::random();
    let first = log_of(&SigningKey::generate(), topic, 1).remove(0);
    let row = json!({
        "topic": topic.to_hex(),
        "log": tool_relay::author_log_of(&first).to_string(),
        "seq": 0,
        "hash": first.hash.to_hex(),
        "backlink": null,
        "header": BASE64.encode(first.header.encode()),
        "body": first.body.as_ref().map(|body| BASE64.encode(body.as_bytes())),
    });

    let called = post_json_bypassing_the_client(
        "rest/v1/rpc/store_operations",
        json!({ "operations": [row] }),
    )
    .await;
    assert!(!called.status().is_success(), "{called:?}");
    let inserted = post_json_bypassing_the_client("rest/v1/operations", row).await;
    assert!(!inserted.status().is_success(), "{inserted:?}");

    assert!(held(topic).await.is_none());
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn a_push_longer_than_one_request_is_kept_whole() {
    let topic = Topic::random();
    let log = log_of(&SigningKey::generate(), topic, 2500);
    let author_log = tool_relay::author_log_of(&log[0]);
    let refused = supabase()
        .store(&network(), BTreeMap::from([(topic, log)]))
        .await
        .unwrap();
    assert!(refused.is_empty());

    let kept = held(topic).await.unwrap();
    assert_eq!(kept.heights, BTreeMap::from([(author_log, 2499)]));
}

fn list_tool_of(author: Author) -> Arc<Tool> {
    let tool = TestTool::new()
        .open_topic("items")
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        )
        .bundle()
            .with_genesis_of(author, GenesisNonce::from([0; 16]))
            .compile()
            .unwrap();
    Arc::new(tool)
}

async fn open_list(
    dir: &Path,
    credentials: &Credentials,
    author: &Credentials,
) -> (ToolNode, Blobs) {
    let author = tool_node::author(&author.verifying_key());
    let tool = list_tool_of(author);
    let blobs = Blobs::open(&dir.join("blobs")).await.unwrap();
    let relays = Some(supabase().relays());
    let node = open_node_of_installed_tool(tool, credentials, blobs.clone(), relays, dir).await;
    if node.author() == author {
        node.versions().publish_first_version().await.unwrap();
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
    let items = marta.subscribe_to_open_topic("items", "").await.unwrap();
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
    let joans_items = joan.subscribe_to_open_topic("items", "").await.unwrap();
    let texts = until("Marta's items arrive", async || {
        let texts: Vec<String> = ops_in(&joan, joans_items.id())
            .into_iter()
            .filter(|op| op.written.author == author)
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

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn only_a_device_signed_in_with_its_key_stores() {
    let topic = Topic::random();
    let log = log_of(&SigningKey::generate(), topic, 1);
    let answer = reqwest::Client::new()
        .post(format!(
            "{}/functions/v1/store-operations",
            std::env::var("SUPABASE_URL").unwrap()
        ))
        .header("apikey", std::env::var("SUPABASE_KEY").unwrap())
        .json(&json!({
            "network": network().to_string(),
            "operations": { topic.to_hex(): [{
                "header": BASE64.encode(log[0].header.encode()),
                "body": log[0].body.as_ref().map(|body| BASE64.encode(body.as_bytes())),
            }] },
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
    assert!(held(topic).await.is_none());
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn a_device_registers_what_it_is_pushed_for() {
    let supabase = supabase_as(Credentials::generate());
    let (kept, removed) = (NetworkId::from([9; 32]), NetworkId::from([10; 32]));
    let (one, other) = (TopicId::from([1; 32]), TopicId::from([2; 32]));

    supabase.register_push_token("a token").await.unwrap();
    supabase.register_push_token("a newer token").await.unwrap();
    supabase
        .set_push_subscriptions(&HashMap::from([
            (kept, vec![one, other]),
            (removed, vec![one]),
        ]))
        .await
        .unwrap();
    supabase
        .set_push_subscriptions(&HashMap::from([(kept, vec![other])]))
        .await
        .unwrap();
    let token = supabase.access_token().await.unwrap();
    let rows: Vec<serde_json::Value> = reqwest::Client::new()
        .get(format!(
            "{}/rest/v1/push_subscriptions?select=network_id,topic_id",
            std::env::var("SUPABASE_URL").unwrap()
        ))
        .header("apikey", std::env::var("SUPABASE_KEY").unwrap())
        .bearer_auth(&token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        rows,
        [json!({ "network_id": kept.to_string(), "topic_id": other.to_string() })]
    );
    supabase.unregister_push_token().await.unwrap();

    let answer = reqwest::Client::new()
        .post(format!(
            "{}/rest/v1/push_tokens",
            std::env::var("SUPABASE_URL").unwrap()
        ))
        .header("apikey", std::env::var("SUPABASE_KEY").unwrap())
        .bearer_auth(token)
        .json(&json!({
            "public_key": Credentials::generate().verifying_key().to_hex(),
            "fcm_token": "not mine",
        }))
        .send()
        .await
        .unwrap();
    assert!(answer.status().is_client_error(), "{answer:?}");
}

async fn user_of(supabase: &Supabase) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let token = supabase.access_token().await.unwrap();
    let claims = URL_SAFE_NO_PAD
        .decode(token.split('.').nth(1).unwrap())
        .unwrap();
    let claims: serde_json::Value = serde_json::from_slice(&claims).unwrap();
    claims["sub"].as_str().unwrap().to_string()
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn an_operation_is_pushed_to_every_follower_but_its_author_and_its_uploader() {
    let network = NetworkId::from([11; 32]);
    let topic = TopicId::from(<[u8; 32]>::try_from(unique_bytes(32)).unwrap());
    let [author, uploader, follower] = [(); 3].map(|()| Credentials::generate());
    for (credentials, token) in [
        (&author, "author's"),
        (&uploader, "uploader's"),
        (&follower, "follower's"),
    ] {
        let device = supabase_as(credentials.clone());
        device.register_push_token(token).await.unwrap();
        device
            .set_push_subscriptions(&HashMap::from([(network, vec![topic])]))
            .await
            .unwrap();
    }

    // Only the Edge Functions hold this key.
    let secret = std::env::var("SUPABASE_SECRET_KEY").expect("SUPABASE_SECRET_KEY is set");
    let targets: Vec<serde_json::Value> = reqwest::Client::new()
        .post(format!(
            "{}/rest/v1/rpc/push_targets",
            std::env::var("SUPABASE_URL").unwrap()
        ))
        .header("apikey", secret)
        .json(&json!({
            "network": network.to_string(),
            "uploader": user_of(&supabase_as(uploader.clone())).await,
            "stored": [{
                "topic": topic.to_string(),
                "log": format!("{}.{}", author.verifying_key().to_hex(), "00".repeat(32)),
                "seq": 0,
                "hash": "11".repeat(32),
            }],
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let tokens: Vec<&str> = targets
        .iter()
        .map(|target| target["fcm_token"].as_str().unwrap())
        .collect();
    assert_eq!(tokens, ["follower's"]);
}

struct AuthorsDevice {
    author: Author,
    supabase: Supabase,
}

fn new_authors_device() -> AuthorsDevice {
    let credentials = Credentials::generate();
    AuthorsDevice {
        author: tool_node::author(&credentials.verifying_key()),
        supabase: supabase_as(credentials),
    }
}

impl AuthorsDevice {
    /// Of a tool this device made.
    fn linked_tool(&self, authors: &[&AuthorsDevice]) -> LinkedTool {
        LinkedTool {
            network: NetworkId::from([11; 32]),
            made_by: self.author,
            authors: authors.iter().map(|device| device.author).collect(),
        }
    }

    async fn publish(&self, tool: &LinkedTool, bundle: BundleHash) -> Option<InviteCode> {
        let published = self.supabase.publish_invite_link(tool, &bundle).await;
        published.unwrap()
    }

    async fn reset(&self, tool: &LinkedTool, bundle: BundleHash) -> Option<InviteCode> {
        let reset = self.supabase.reset_invite_link(tool, &bundle).await;
        reset.unwrap()
    }
}

async fn code_of(tool: &LinkedTool) -> Option<InviteCode> {
    let asked = supabase()
        .invite_code_of(&tool.made_by, &tool.network)
        .await;
    asked.unwrap()
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn an_invite_link_stays_the_same_from_one_version_to_the_next() {
    let marta = new_authors_device();
    let tool = marta.linked_tool(&[&marta]);
    let (first, second) = (BundleHash::of(b"first"), BundleHash::of(b"second"));
    assert_eq!(code_of(&tool).await, None);

    let code = marta.publish(&tool, first).await.unwrap();
    let again = marta.publish(&tool, second).await.unwrap();

    assert_eq!(again, code);
    assert_eq!(code_of(&tool).await, Some(code));
    assert_eq!(
        supabase().open_invite_link(&code).await.unwrap(),
        Some(InvitedTool {
            author: marta.author,
            bundle: second
        })
    );
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn a_link_that_was_reset_leads_nowhere() {
    let marta = new_authors_device();
    let tool = marta.linked_tool(&[&marta]);
    let bundle = BundleHash::of(b"first");
    let old = marta.publish(&tool, bundle).await.unwrap();

    let new = marta.reset(&tool, bundle).await.unwrap();

    let anyone = supabase();
    assert_eq!(anyone.open_invite_link(&old).await.unwrap(), None);
    let opened = anyone.open_invite_link(&new).await.unwrap();
    assert_eq!(opened.map(|invited| invited.bundle), Some(bundle));
    assert_eq!(code_of(&tool).await, Some(new));
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn only_its_authors_change_a_tools_link() {
    let marta = new_authors_device();
    let joan = new_authors_device();
    let bundle = BundleHash::of(b"first");
    let (martas, with_joan) = (
        marta.linked_tool(&[&marta]),
        marta.linked_tool(&[&marta, &joan]),
    );
    assert_eq!(joan.publish(&with_joan, bundle).await, None);
    let code = marta.publish(&martas, bundle).await.unwrap();
    assert_eq!(joan.publish(&with_joan, bundle).await, None);
    assert_eq!(joan.reset(&with_joan, bundle).await, None);
    assert_eq!(code_of(&martas).await, Some(code));

    marta.publish(&with_joan, bundle).await.unwrap();
    let without_marta = marta.linked_tool(&[&joan]);
    let joans = joan.reset(&without_marta, bundle).await.unwrap();

    assert_ne!(joans, code);
    assert_eq!(marta.reset(&martas, bundle).await, None);
    assert_eq!(code_of(&martas).await, Some(joans));
}

#[tokio::test]
#[ignore = "needs a local Supabase"]
async fn nobody_lists_the_invite_links_or_makes_one_without_signing_in() {
    let marta = new_authors_device();
    let tool = marta.linked_tool(&[&marta]);
    let bundle = BundleHash::of(b"first");
    marta.publish(&tool, bundle).await.unwrap();
    let url = std::env::var("SUPABASE_URL").unwrap();
    let key = std::env::var("SUPABASE_KEY").unwrap();
    let http = reqwest::Client::new();

    let listed = http
        .get(format!("{url}/rest/v1/invite_links"))
        .header("apikey", &key)
        .bearer_auth(supabase().access_token().await.unwrap())
        .send()
        .await
        .unwrap();
    assert!(!listed.status().is_success(), "{listed:?}");
    for function in ["publish_invite_link", "reset_invite_link"] {
        let made = http
            .post(format!("{url}/rest/v1/rpc/{function}"))
            .header("apikey", &key)
            .json(&json!({
                "author": tool.made_by,
                "network_id": tool.network,
                "bundle": bundle,
                "authors": tool.authors,
            }))
            .send()
            .await
            .unwrap();
        assert!(!made.status().is_success(), "{made:?}");
    }
}

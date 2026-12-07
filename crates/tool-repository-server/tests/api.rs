use std::{collections::BTreeMap, net::SocketAddr, sync::Arc};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::Value;
use tool::ToolBundle;
use tool_repository::{Policy, ToolRepository};
use tool_repository_server::{Config, Quota, Usage, router};
use tower::ServiceExt;

fn zip(validate: &str) -> Vec<u8> {
    let files = BTreeMap::from([
        (
            "manifest.json",
            r#"{ "name": "Llista de la compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg xmlns='http://www.w3.org/2000/svg'/>"),
        ("README.md", "# An eina de butxaca"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        ("topics/items/ops/add-item/validate.js", validate),
    ]);
    ToolBundle::new(
        files
            .into_iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect(),
    )
    .unwrap()
    .to_zip()
    .unwrap()
}

const SOUND: &str = "export function validate(op) { return typeof op.payload.text === 'string'; }";

struct Api {
    app: Router,
    _dir: tempfile::TempDir,
}

impl Api {
    async fn new(policy: Policy) -> Self {
        Self::with_quota(policy, Quota::default()).await
    }

    async fn with_quota(policy: Policy, quota: Quota) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let repository: Arc<ToolRepository> =
            ToolRepository::open(dir.path(), policy).await.unwrap();
        let usage =
            Usage::open(&dir.path().join("usage.sqlite"), quota, repository.clone()).unwrap();
        Api {
            app: router(repository, usage, Config::new("the-endpoint".to_string())),
            _dir: dir,
        }
    }

    async fn call(
        &self,
        method: Method,
        uri: &str,
        body: Vec<u8>,
    ) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut request = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::from(body))
            .unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>().unwrap()));
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let body = response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec();
        (status, headers, body)
    }
}

fn json(body: &[u8]) -> Value {
    serde_json::from_slice(body).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_is_checked_uploaded_and_downloaded() {
    let api = Api::new(Policy::default()).await;

    let (status, _, body) = api.call(Method::POST, "/check", zip(SOUND)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json(&body)["valid"], true);

    let (status, _, body) = api.call(Method::POST, "/tools", zip(SOUND)).await;
    assert_eq!(status, StatusCode::CREATED);
    let uploaded = json(&body);
    let hash = uploaded["hash"].as_str().unwrap().to_string();
    assert_eq!(
        uploaded["installUrl"],
        format!("https://einesdebutxaca.cat/install?tool={hash}")
    );

    let (status, _, _) = api.call(Method::POST, "/tools", zip(SOUND)).await;
    assert_eq!(status, StatusCode::OK);

    let (status, headers, body) = api
        .call(Method::GET, &format!("/tools/{hash}"), vec![])
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, zip(SOUND));
    assert_eq!(
        headers["content-disposition"],
        "attachment; filename=\"Llista de la compra.tool\""
    );
    assert_eq!(headers["etag"], format!("\"{hash}\""));

    let (_, _, body) = api.call(Method::GET, "/health", vec![]).await;
    assert_eq!(json(&body)["endpointId"], "the-endpoint");
}

#[tokio::test(flavor = "multi_thread")]
async fn broken_or_unknown_tools_are_refused() {
    let api = Api::new(Policy::default()).await;
    let broken = zip("export function validate(op) { return true }}");

    let (status, _, body) = api.call(Method::POST, "/check", broken.clone()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json(&body)["valid"], false);

    let (status, _, body) = api.call(Method::POST, "/tools", broken).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = &json(&body)["problems"][0];
    assert!(problem["at"].as_str().unwrap().ends_with("validate.js"));
    assert_eq!(problem["kind"], "invalid-script");

    let unknown = "0".repeat(64);
    let (status, _, _) = api
        .call(Method::GET, &format!("/tools/{unknown}"), vec![])
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = api.call(Method::GET, "/tools/not-a-hash", vec![]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn large_tools_and_floods_are_turned_away() {
    let api = Api::new(Policy {
        max_tool_bytes: 2000,
        ..Policy::default()
    })
    .await;
    let (status, _, _) = api.call(Method::POST, "/tools", vec![0; 5000]).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);

    let mut statuses = Vec::new();
    for _ in 0..6 {
        statuses.push(api.call(Method::POST, "/tools", zip(SOUND)).await.0);
    }
    assert_eq!(
        statuses.last(),
        Some(&StatusCode::TOO_MANY_REQUESTS),
        "{statuses:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn over_quota_the_least_used_tool_goes() {
    let first = zip(SOUND);
    let second = zip("export function validate(op) { return op.payload.text.length > 0; }");
    let api = Api::with_quota(
        Policy::default(),
        Quota {
            // Two tools pass the high watermark; one alone is under the low one.
            bytes: first.len() as u64 * 2,
            ..Quota::default()
        },
    )
    .await;
    let mut hashes = Vec::new();
    for tool in [first, second] {
        let (status, _, body) = api.call(Method::POST, "/tools", tool).await;
        assert_eq!(status, StatusCode::CREATED);
        hashes.push(json(&body)["hash"].as_str().unwrap().to_string());
    }
    for _ in 0..100 {
        let mut kept = 0;
        for hash in &hashes {
            let (status, _, _) = api
                .call(Method::GET, &format!("/tools/{hash}"), vec![])
                .await;
            kept += usize::from(status == StatusCode::OK);
        }
        if kept == 1 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("both tools are still kept");
}

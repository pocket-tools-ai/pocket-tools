use std::{
    collections::BTreeMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::Value;
use tool::ToolBundle;
use tools_server::{Config, router};
use tower::ServiceExt;

fn zip(validate: &str) -> Vec<u8> {
    zip_of(validate, true)
}

fn zip_of(validate: &str, with_readme: bool) -> Vec<u8> {
    let mut files = BTreeMap::from([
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
    if !with_readme {
        files.remove("README.md");
    }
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

type Received = Arc<Mutex<Vec<Vec<u8>>>>;

struct Api {
    app: Router,
    mailbox: Received,
}

impl Api {
    async fn new() -> Self {
        Self::with(|_| {}).await
    }

    /// The API, handing tools to a mailbox that only remembers what it got.
    async fn with(configure: impl FnOnce(&mut Config)) -> Self {
        let mailbox = Received::default();
        let received = mailbox.clone();
        let fake = Router::new().route(
            "/blobs/upload",
            axum::routing::post(move |body: axum::body::Bytes| async move {
                received.lock().unwrap().push(body.to_vec());
                axum::Json(serde_json::json!({ "hash": "" }))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mailbox_url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, fake).await });
        let mut config = Config::new(mailbox_url);
        configure(&mut config);
        Api {
            app: router(config),
            mailbox,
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
async fn a_tool_that_passes_goes_to_the_mailbox() {
    let api = Api::new().await;

    let (status, _, body) = api.call(Method::POST, "/check", zip(SOUND)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json(&body)["valid"], true);
    assert!(api.mailbox.lock().unwrap().is_empty());

    let (status, _, body) = api.call(Method::POST, "/tools", zip(SOUND)).await;
    assert_eq!(status, StatusCode::OK);
    let uploaded = json(&body);
    let hash = uploaded["hash"].as_str().unwrap().to_string();
    assert_eq!(hash, blake3::hash(&zip(SOUND)).to_hex().to_string());
    assert_eq!(
        uploaded["installUrl"],
        format!("https://einesdebutxaca.cat/install?tool={hash}")
    );
    assert_eq!(*api.mailbox.lock().unwrap(), vec![zip(SOUND)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_tool_is_refused_and_not_handed_on() {
    let api = Api::new().await;
    let broken = zip("export function validate(op) { return true }}");

    let (status, _, body) = api.call(Method::POST, "/check", broken.clone()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json(&body)["valid"], false);

    let (status, _, body) = api.call(Method::POST, "/tools", broken).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = &json(&body)["problems"][0];
    assert!(problem["at"].as_str().unwrap().ends_with("validate.js"));
    assert_eq!(problem["kind"], "invalid-script");
    assert!(api.mailbox.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn large_tools_and_floods_are_turned_away() {
    let api = Api::with(|config| config.max_zipped_tool_bytes = 2000).await;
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
async fn a_missing_readme_is_noted() {
    let api = Api::new().await;
    let (_, _, body) = api.call(Method::POST, "/check", zip_of(SOUND, false)).await;
    let report = json(&body);
    assert_eq!(report["valid"], true);
    assert_eq!(report["notes"][0]["kind"], "readme-missing");
    let (_, _, body) = api.call(Method::POST, "/check", zip(SOUND)).await;
    assert_eq!(json(&body)["notes"], serde_json::json!([]));
}

//! The tool viewer as someone without the app meets it: a link Marta shared
//! opens her tool, live, with what she writes arriving as she writes it, and
//! nothing written from here.

use std::{collections::BTreeMap, net::SocketAddr, sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};
use tool::{BundleHash, GenesisNonce, Tool, ToolBundle, TopicId};
use tool_node::{
    Blobs, Credentials, ToolNode, ToolNodeConfig,
    testing::{MemRelay, until},
};
use tool_viewer::{Config, Limits, NEEDS_THE_APP, Viewers, router};

const FILES: [(&str, &str); 9] = [
    (
        "view/ui/manifest.json",
        r#"{ "name": "Compra", "icon": "icon.svg" }"#,
    ),
    ("view/ui/icon.svg", "<svg/>"),
    ("view/ui/index.html", "<h1>Compra</h1>"),
    ("rules/topics/items/topic.json", r#"{ "private": false }"#),
    (
        "rules/topics/items/ops/add-item/schema.json",
        r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
    ),
    (
        "rules/topics/items/ops/add-item/validate.js",
        "export function validate(op) { return op.payload.text.trim().length > 0; }",
    ),
    ("rules/topics/secrets/topic.json", r#"{ "private": true }"#),
    (
        "rules/topics/secrets/ops/add-item/schema.json",
        r#"{ "type": "object" }"#,
    ),
    (
        "rules/topics/secrets/ops/add-item/validate.js",
        "export function validate() { return true; }",
    ),
];

/// Marta's shopping list, on her device.
struct Martas {
    node: ToolNode,
    bundle: BundleHash,
    items: TopicId,
    _dir: tempfile::TempDir,
}

fn list_of(credentials: &Credentials) -> Arc<Tool> {
    let files: BTreeMap<String, Vec<u8>> = FILES
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    let author = tool_node::author(&credentials.verifying_key());
    let tool = ToolBundle::new(files)
        .unwrap()
        .made_by(author, GenesisNonce::from([7; 16]))
        .compile()
        .unwrap();
    Arc::new(tool)
}

/// Marta makes the list, writes in it, and shares it: the relay holds its
/// bundle. Unless `publish`, she never publishes it as a version, and so
/// can't write in it either.
async fn marta_shares(relay: &MemRelay, publish: bool) -> Martas {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let tool = list_of(&credentials);
    let blobs = Blobs::open(&dir.path().join("blobs")).await.unwrap();
    let (bundle, _kept) = blobs.put_bundle(tool.bundle()).await.unwrap();
    blobs
        .keep_running(tool.network_id(), &[bundle])
        .await
        .unwrap();
    let parts = tool.parts();
    std::fs::create_dir_all(dir.path().join("network")).unwrap();
    let node = ToolNode::open(ToolNodeConfig {
        tool,
        credentials,
        blobs,
        relays: Some(relay.relays()),
        iroh_relay: None,
        dir: dir.path().join("network"),
    })
    .await
    .unwrap();
    if publish {
        node.versions()
            .publish_version(bundle, parts, None)
            .await
            .unwrap();
    }
    node.blobs().upload_bundle(bundle).await.unwrap();
    let items = node.topic("items", "").await.unwrap();
    if publish {
        items
            .publish("add-item", json!({ "text": "pomes" }), vec![])
            .await
            .unwrap();
    }
    Martas {
        items: items.id(),
        node,
        bundle,
        _dir: dir,
    }
}

struct Viewer {
    url: String,
    viewers: Viewers,
    _dir: tempfile::TempDir,
}

async fn viewer(relay: &MemRelay, limits: Limits) -> Viewer {
    let dir = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (app, viewers) = router(Config {
        data_dir: dir.path().to_path_buf(),
        public_url: url.clone(),
        app_site: "https://einesdebutxaca.cat".to_string(),
        relays: relay.relays(),
        iroh_relay: None,
        well_known_dir: None,
        limits,
    })
    .await
    .unwrap();
    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
    });
    Viewer {
        url,
        viewers,
        _dir: dir,
    }
}

fn limits() -> Limits {
    Limits {
        idle: Duration::ZERO,
        versions_patience: Duration::from_secs(20),
        ..Limits::default()
    }
}

/// The page around the tool, as a browser has it: what it sends the
/// viewer, and what it hears back.
struct Page {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    last_id: u64,
    /// What the tool heard that was not an answer.
    heard: Vec<Value>,
}

impl Page {
    async fn open(viewer: &Viewer, bundle: BundleHash) -> (Page, Value) {
        let socket_url = format!(
            "{}/__socket/{}",
            viewer.url.replace("http", "ws"),
            bundle.link_name()
        );
        let (socket, _) = connect_async(socket_url).await.unwrap();
        let mut page = Page {
            socket,
            last_id: 0,
            heard: Vec::new(),
        };
        let first = page.next().await;
        (page, first)
    }

    async fn next(&mut self) -> Value {
        let patience = Duration::from_secs(60);
        loop {
            let message = tokio::time::timeout(patience, self.socket.next())
                .await
                .expect("the viewer said something in time")
                .expect("the socket is open")
                .unwrap();
            if let Message::Text(text) = message {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    /// What the viewer answers the call, as the page hears it.
    async fn call(&mut self, method: &str, args: Value) -> Value {
        self.last_id += 1;
        let id = self.last_id;
        let call = json!({ "id": id, "method": method, "args": args });
        self.socket
            .send(Message::text(call.to_string()))
            .await
            .unwrap();
        loop {
            let message = self.next().await;
            if message["kind"] == "result" && message["id"] == id {
                return message;
            }
            self.heard.push(message);
        }
    }

    async fn value(&mut self, method: &str, args: Value) -> Value {
        let answer = self.call(method, args).await;
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        answer["value"].clone()
    }

    /// Every item's text in the topic, as the tool reads them.
    async fn texts(&mut self, topic: &TopicId) -> Vec<String> {
        let logs = self.value("allLogsForTopic", json!([topic])).await;
        let mut texts = Vec::new();
        for log in logs.as_array().unwrap() {
            let ops = self
                .value("getLog", json!([topic, log["logId"], 0, log["length"]]))
                .await;
            for op in ops.as_array().unwrap() {
                texts.push(op["payload"]["text"].as_str().unwrap().to_string());
            }
        }
        texts.sort();
        texts
    }
}

async fn get(url: &str) -> reqwest::Response {
    reqwest::get(url).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_link_shows_the_tool_live_and_only_to_look_at() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let viewer = viewer(&relay, limits()).await;
    let bundle = marta.bundle;
    let name = bundle.link_name();

    // The link, deep inside the tool, is a page: the route after the `#`
    // never reaches the viewer.
    let page = get(&format!("{}/{name}#/item/abc/", viewer.url)).await;
    assert_eq!(page.status(), 200);
    assert!(
        page.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("default-src 'self'")
    );
    assert!(page.text().await.unwrap().contains("/__viewer/host.js"));
    // The app's dialog comes with it.
    for file in ["framework7.min.js", "framework7.min.css"] {
        let served = get(&format!("{}/__viewer/{file}", viewer.url)).await;
        assert_eq!(served.status(), 200, "{file}");
    }
    // Only a bundle is a path, not a route.
    // Nor is a hash in hex, as links once named it.
    for nowhere in [
        "hola".to_string(),
        format!("{name}/item/abc/"),
        bundle.to_string(),
    ] {
        let page = get(&format!("{}/{nowhere}", viewer.url)).await;
        assert_eq!(page.status(), 404, "/{nowhere}");
    }
    for typed in [name.clone(), format!("{name}/")] {
        let page = get(&format!("{}/{typed}", viewer.url)).await;
        assert_eq!(page.status(), 200, "/{typed}");
    }

    // The page opens the tool.
    let (mut page, ready) = Page::open(&viewer, bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    assert_eq!(ready["name"], "Compra");
    let network = marta.node.tool().network_id().to_string();
    assert_eq!(ready["tool"], network);

    // Its files, kept to their own folder.
    let folder = format!("{}/__tool/{network}/", viewer.url);
    let index = get(&format!("{folder}index.html")).await;
    assert_eq!(index.status(), 200);
    let policy = index.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        policy.starts_with(&format!("default-src {folder} ")),
        "{policy}"
    );
    assert_eq!(index.text().await.unwrap(), "<h1>Compra</h1>");
    let api = get(&format!("{folder}__api.js"))
        .await
        .text()
        .await
        .unwrap();
    assert!(api.contains("export function showingRoute"));
    assert!(api.contains("export const readOnly"));
    assert!(api.contains("export function offerApp"));

    // What Marta wrote.
    let items = page.value("topic", json!(["items", ""])).await;
    assert_eq!(items, json!(marta.items));
    let mut shown = Vec::new();
    for _ in 0..300 {
        shown = page.texts(&marta.items).await;
        if shown == ["pomes"] {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert_eq!(shown, ["pomes"]);

    // What she writes now arrives as she writes it.
    let topic = marta.node.open_topic(&marta.items).unwrap();
    topic
        .publish("add-item", json!({ "text": "peres" }), vec![])
        .await
        .unwrap();
    let grown = loop {
        let heard = match page.heard.pop() {
            Some(heard) => heard,
            None => page.next().await,
        };
        if heard["kind"] == "newOperations" && heard["grown"]["length"] == 2 {
            break heard;
        }
    };
    assert_eq!(grown["grown"]["topicId"], json!(marta.items));
    assert_eq!(page.texts(&marta.items).await, ["peres", "pomes"]);

    // Nothing is written from here: the page offers the app instead.
    let written = page
        .call(
            "createOperation",
            json!([marta.items, "add-item", { "text": "pa" }, {}]),
        )
        .await;
    assert_eq!(written["needsApp"], true);
    assert_eq!(written["error"], NEEDS_THE_APP);
    for method in ["myKeyBundle", "createSpace"] {
        let args = if method == "createSpace" {
            json!(["secrets"])
        } else {
            json!([])
        };
        assert_eq!(page.call(method, args).await["needsApp"], true, "{method}");
    }
    assert_eq!(page.value("me", json!([])).await, Value::Null);
    assert!(
        page.call("topic", json!(["secrets", ""]))
            .await
            .get("error")
            .is_some()
    );
    assert!(page.call("fly", json!([])).await.get("error").is_some());
    assert_eq!(page.texts(&marta.items).await, ["peres", "pomes"]);

    // Once nobody looks, the tool's node closes, and its files are gone
    // from the web.
    drop(page);
    until("the tool closes", async || {
        viewer.viewers.close_idle().await;
        (viewer.viewers.open_count() == 0).then_some(())
    })
    .await;
    assert_eq!(get(&format!("{folder}index.html")).await.status(), 404);

    // The next visit finds it again.
    let (mut page, ready) = Page::open(&viewer, bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    // Syncing only what its pages read now.
    assert_eq!(page.value("listTopics", json!([])).await, json!([]));
    let items = page.value("topic", json!(["items", ""])).await;
    assert_eq!(items, json!(marta.items));
    until("what Marta wrote is shown again", async || {
        (page.texts(&marta.items).await == ["peres", "pomes"]).then_some(())
    })
    .await;
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bundle_its_author_never_published_is_not_shown() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, false).await;
    let limits = Limits {
        versions_patience: Duration::from_secs(2),
        ..limits()
    };
    let viewer = viewer(&relay, limits).await;
    let (_, failed) = Page::open(&viewer, marta.bundle).await;
    assert_eq!(failed["kind"], "failed", "{failed}");
    assert!(
        failed["reason"].as_str().unwrap().contains("not published"),
        "{failed}"
    );
    assert_eq!(viewer.viewers.open_count(), 0);
    // Nothing of it is kept.
    let networks = viewer._dir.path().join("networks");
    assert_eq!(std::fs::read_dir(networks).unwrap().count(), 0);

    let nowhere: BundleHash = "ab".repeat(32).parse().unwrap();
    let (_, failed) = Page::open(&viewer, nowhere).await;
    assert_eq!(failed["kind"], "failed", "{failed}");
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_nobody_looked_at_for_long_is_let_go() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let limits = Limits {
        retention: Duration::ZERO,
        ..limits()
    };
    let viewer = viewer(&relay, limits).await;
    let (page, ready) = Page::open(&viewer, marta.bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");

    // Not while someone looks.
    viewer.viewers.let_go_of_forgotten().await;
    assert_eq!(viewer.viewers.open_count(), 1);

    drop(page);
    until("the tool closes", async || {
        viewer.viewers.close_idle().await;
        (viewer.viewers.open_count() == 0).then_some(())
    })
    .await;
    viewer.viewers.let_go_of_forgotten().await;
    let networks = viewer._dir.path().join("networks");
    assert_eq!(std::fs::read_dir(networks).unwrap().count(), 0);

    // And all of it comes back for whoever looks next.
    let (_, ready) = Page::open(&viewer, marta.bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_has_the_viewer_sync_so_many_topics() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let limits = Limits {
        topics_per_page: 2,
        ..limits()
    };
    let viewer = viewer(&relay, limits).await;
    let (mut page, _) = Page::open(&viewer, marta.bundle).await;
    for key in ["a", "b", "a"] {
        page.value("topic", json!(["items", key])).await;
    }
    let refused = page.call("topic", json!(["items", "c"])).await;
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("more than 2 topics")
    );

    // Another page counts its own.
    let (mut other, _) = Page::open(&viewer, marta.bundle).await;
    other.value("topic", json!(["items", "c"])).await;
    marta.node.close().await;
}

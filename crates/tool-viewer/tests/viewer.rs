use std::{net::SocketAddr, sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};
use tool::{
    Author, BlobHash, BundleHash, GenesisNonce, InviteCode, RulesHash, Tool, TopicId,
    testing::TestTool,
};
use tool_node::{
    Blobs, Credentials, ToolNode,
    testing::{MemRelay, open_node_of_installed_tool, until},
};
use tool_relay::{InviteLinks, LinkedTool, testing::MemInviteLinks};
use tool_viewer::{
    Config, LINK_LEADS_NOWHERE, Limits, NEEDS_THE_APP, NEWER_VERSION, OpenTools, router,
};

struct Martas {
    node: ToolNode,
    bundle: BundleHash,
    items: TopicId,
    credentials: Credentials,
    _dir: tempfile::TempDir,
}

impl Martas {
    fn links_at(&self, viewer: &Viewer) -> MemInviteLinks {
        viewer.links.from_device(self.node.author())
    }

    /// The tool's link is the same whatever version it has whoever opens it install.
    async fn invites_to(&self, viewer: &Viewer, bundle: BundleHash) -> InviteCode {
        let links = self.links_at(viewer);
        let linked = self.linked_by(self.node.author());
        let published = links.publish_invite_link(&linked, &bundle).await;
        published.unwrap().expect("it is her tool")
    }

    fn linked_by(&self, author: Author) -> LinkedTool {
        LinkedTool {
            network: self.node.tool().network_id(),
            made_by: author,
            authors: vec![author],
        }
    }
}

fn list_of(credentials: &Credentials) -> Arc<Tool> {
    list_showing(credentials, "<h1>Compra</h1>")
}

/// The same tool to whoever has only its bundle: anyone can copy a genesis.
fn list_showing(credentials: &Credentials, page: &str) -> Arc<Tool> {
    let author = tool_node::author(&credentials.verifying_key());
    let tool = TestTool::new()
        .file(
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg", "language": "ca", "translations": { "en": { "name": "Shopping" } } }"#,
        )
        .file("translations/ca.json", r#"{ "messages": { "add": "Afegeix" } }"#)
        .file("translations/en.json", r#"{ "messages": { "add": "Add" } }"#)
        .ui("index.html", page)
        .open_topic("items")
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        )
        .group_topic("secrets")
        .op(
            "secrets",
            "add-item",
            r#"{ "type": "object" }"#,
            "export function validate() { return true; }",
        )
        .query(
            "texts",
            "export function query({ key }, ctx) {
                const topic = ctx.topic('items', key);
                const texts = ctx.allLogsForTopic(topic)
                    .flatMap(log => ctx.getLog(topic, log.logId, 0, log.length))
                    .map(op => op.payload.text);
                return { texts, me: ctx.me() };
            }",
        )
        .query(
            "ask",
            "export function query({ method, args }, ctx) { return ctx[method](...args); }",
        )
        .mutation("add", "export function mutate() { return null; }")
        .bundle()
        .with_genesis_of(author, GenesisNonce::from([7; 16]))
        .compile()
        .unwrap();
    Arc::new(tool)
}

/// Without `publish` she can't write in it either.
async fn marta_shares(relay: &MemRelay, publish: bool) -> Martas {
    let dir = tempfile::tempdir().unwrap();
    let credentials = Credentials::generate();
    let tool = list_of(&credentials);
    let blobs = Blobs::open(&dir.path().join("blobs")).await.unwrap();
    let bundle = tool.bundle().hash();
    let network_dir = dir.path().join("network");
    std::fs::create_dir_all(&network_dir).unwrap();
    let relays = Some(relay.relays());
    let node = open_node_of_installed_tool(tool, &credentials, blobs, relays, &network_dir).await;
    if publish {
        node.versions().publish_first_version().await.unwrap();
    }
    node.blobs().upload_bundle(bundle).await.unwrap();
    let items = node.subscribe_to_open_topic("items", "").await.unwrap();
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
        credentials,
        _dir: dir,
    }
}

struct Viewer {
    url: String,
    open_tools: OpenTools,
    links: MemInviteLinks,
    _dir: tempfile::TempDir,
}

async fn viewer(relay: &MemRelay, limits: Limits) -> Viewer {
    let dir = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let links = MemInviteLinks::of_device(tool::Author::fictional("the viewer"));
    let (app, open_tools) = router(Config {
        data_dir: dir.path().to_path_buf(),
        public_urls: vec![url.clone()],
        app_sites: vec!["https://pockettools.ai".to_string()],
        relays: relay.relays(),
        invite_links: Arc::new(links.clone()),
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
        open_tools,
        links,
        _dir: dir,
    }
}

fn limits() -> Limits {
    Limits {
        close_node_after: Duration::ZERO,
        versions_timeout: Duration::from_secs(20),
        ..Limits::default()
    }
}

struct Page {
    socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    last_id: u64,
    heard: Vec<Value>,
}

impl Page {
    async fn open_tool_of(marta: &Martas, viewer: &Viewer, bundle: BundleHash) -> (Page, Value) {
        Page::open(viewer, marta.invites_to(viewer, bundle).await).await
    }

    async fn open(viewer: &Viewer, code: InviteCode) -> (Page, Value) {
        let socket_url = format!(
            "{}/__socket/{}",
            viewer.url.replace("http", "ws"),
            code.link_name()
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
        let timeout = Duration::from_secs(60);
        loop {
            let message = tokio::time::timeout(timeout, self.socket.next())
                .await
                .expect("the viewer said something in time")
                .expect("the socket is open")
                .unwrap();
            if let Message::Text(text) = message {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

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

    /// Through a query, which is how a page reads.
    async fn ask(&mut self, method: &str, args: Value) -> Value {
        let asked = json!(["ask", { "method": method, "args": args }]);
        self.call("query", asked).await
    }

    async fn read(&mut self, method: &str, args: Value) -> Value {
        let answer = self.ask(method, args).await;
        assert!(answer.get("error").is_none(), "{method}: {answer}");
        answer["value"]["output"].clone()
    }

    async fn texts(&mut self, topic: &TopicId) -> Vec<String> {
        let logs = self.read("allLogsForTopic", json!([topic])).await;
        let mut texts = Vec::new();
        for log in logs.as_array().unwrap() {
            let ops = self
                .read("getLog", json!([topic, log["logId"], 0, log["length"]]))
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
    let name = marta.invites_to(&viewer, bundle).await.link_name();

    let page = get(&format!("{}/{name}#/item/abc/", viewer.url)).await;
    assert_eq!(page.status(), 200);
    assert!(
        page.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("default-src 'self'")
    );
    assert!(page.text().await.unwrap().contains("/__viewer/host.js"));
    for file in ["framework7.min.js", "framework7.min.css"] {
        let served = get(&format!("{}/__viewer/{file}", viewer.url)).await;
        assert_eq!(served.status(), 200, "{file}");
    }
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

    let (mut page, ready) = Page::open_tool_of(&marta, &viewer, bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    assert_eq!(ready["name"], "Compra");
    let tool_id = marta.node.tool().id().to_string();
    assert_eq!(ready["tool"], tool_id);
    // Whoever had it could join the network.
    let network_id = marta.node.tool().network_id().to_string();
    assert!(!ready.to_string().contains(&network_id), "{ready}");

    let folder = format!("{}/__tool/{tool_id}/", viewer.url);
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
    assert_eq!(
        index.bytes().await.unwrap(),
        tool_frame::with_first_scripts(b"<h1>Compra</h1>", &tool::PreferredLanguages::default())
    );
    let api = get(&format!("{folder}__api.js"))
        .await
        .text()
        .await
        .unwrap();
    assert!(api.contains("export function showingRoute"));
    assert!(api.contains("export const readOnly"));
    assert!(api.contains("export function offerApp"));

    for (languages, name, add) in [("en-GB,ca", "Shopping", "Add"), ("fr", "Compra", "Afegeix")] {
        let texts = get(&format!("{folder}__texts.js?languages={languages}")).await;
        let texts = texts.text().await.unwrap();
        assert!(texts.contains(name) && texts.contains(add), "{texts}");
        let index = get(&format!("{folder}index.html?languages={languages}")).await;
        let asks = format!("__texts.js?languages={languages}\"");
        assert!(index.text().await.unwrap().contains(&asks));
    }

    let items = page.read("topic", json!(["items", ""])).await;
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

    let topic = marta.node.get_open_topic(&marta.items).unwrap();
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

    let typing = json!([marta.items, "typing", {}]);
    for (method, args) in [
        ("mutate", json!(["add", {}, []])),
        ("sendEphemeral", typing),
    ] {
        let written = page.call(method, args).await;
        assert_eq!(written["needsApp"], true, "{method}");
        assert_eq!(written["error"], NEEDS_THE_APP);
    }
    let directly = page.call("topic", json!(["items", ""])).await;
    let why = directly["error"].as_str().unwrap();
    assert!(why.contains("query or a mutation"), "{why}");
    assert_eq!(page.read("me", json!([])).await, Value::Null);
    assert!(
        page.ask("topic", json!(["secrets", ""]))
            .await
            .get("error")
            .is_some()
    );
    assert!(page.call("fly", json!([])).await.get("error").is_some());
    assert_eq!(page.texts(&marta.items).await, ["peres", "pomes"]);

    // from the web.
    drop(page);
    until("the tool closes", async || {
        viewer.open_tools.close_idle().await;
        (viewer.open_tools.open_count() == 0).then_some(())
    })
    .await;
    assert_eq!(get(&format!("{folder}index.html")).await.status(), 404);

    let (mut page, ready) = Page::open_tool_of(&marta, &viewer, bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    assert_eq!(page.read("listTopics", json!([])).await, json!([]));
    let items = page.read("topic", json!(["items", ""])).await;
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
        versions_timeout: Duration::from_secs(2),
        ..limits()
    };
    let viewer = viewer(&relay, limits).await;
    let (_, failed) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert_eq!(failed["kind"], "failed", "{failed}");
    assert!(
        failed["reason"].as_str().unwrap().contains("not published"),
        "{failed}"
    );
    assert_eq!(viewer.open_tools.open_count(), 0);
    let networks = viewer._dir.path().join("networks");
    assert_eq!(std::fs::read_dir(networks).unwrap().count(), 0);

    let nowhere: BundleHash = "ab".repeat(32).parse().unwrap();
    let (_, failed) = Page::open_tool_of(&marta, &viewer, nowhere).await;
    assert_eq!(failed["kind"], "failed", "{failed}");
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn versions_its_author_never_published_hold_up_nobody() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let limits = Limits {
        versions_timeout: Duration::from_secs(8),
        ..limits()
    };
    let viewer = viewer(&relay, limits).await;
    let mut asking = Vec::new();
    for copy in 0..3 {
        let forged = list_showing(&marta.credentials, &format!("<h1>{copy}</h1>"));
        let blobs = marta.node.blobs();
        let all_blobs = blobs.blobs_of_every_tool();
        let _kept = all_blobs.put_bundle(forged.bundle()).await.unwrap();
        blobs.upload_bundle(forged.bundle().hash()).await.unwrap();
        let code = marta.invites_to(&viewer, forged.bundle().hash()).await;
        let url = format!(
            "{}/__socket/{}",
            viewer.url.replace("http", "ws"),
            code.link_name()
        );
        asking.push(connect_async(url).await.unwrap());
        // Before the link leads to the next.
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;

    let asked = std::time::Instant::now();
    let (_, ready) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    let waited = asked.elapsed();
    assert!(waited < Duration::from_secs(5), "waited {waited:?}");
    let tool = ready["tool"].as_str().unwrap();
    let shown = get(&format!("{}/__tool/{tool}/index.html", viewer.url)).await;
    assert!(shown.text().await.unwrap().contains("<h1>Compra</h1>"));
    marta.node.close().await;
}

async fn page_shown(viewer: &Viewer, ready: &Value) -> String {
    assert_eq!(ready["kind"], "ready", "{ready}");
    let tool = ready["tool"].as_str().unwrap();
    let shown = get(&format!("{}/__tool/{tool}/index.html", viewer.url)).await;
    shown.text().await.unwrap()
}

async fn close_unwatched_tool(viewer: &Viewer) {
    until("the tool closes", async || {
        viewer.open_tools.close_idle().await;
        (viewer.open_tools.open_count() == 0).then_some(())
    })
    .await;
}

async fn share_made_up_version(marta: &Martas) -> BundleHash {
    let made_up = list_showing(&marta.credentials, "<h1>Inventada</h1>");
    let blobs = marta.node.blobs();
    let all_blobs = blobs.blobs_of_every_tool();
    let (bundle, _kept) = all_blobs.put_bundle(made_up.bundle()).await.unwrap();
    blobs.upload_bundle(bundle).await.unwrap();
    bundle
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newest_version_the_relay_fails_to_send_opens_no_older_one() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let made_up = share_made_up_version(&marta).await;
    let new = list_showing(&marta.credentials, "<h1>Nova</h1>");
    let new_bundle = new.bundle().hash();
    let versions = marta.node.versions();
    versions
        .publish_new_version(new.bundle().clone())
        .await
        .unwrap();
    marta.node.blobs().upload_bundle(new_bundle).await.unwrap();
    let limit = Duration::from_secs(20);
    marta.node.close_once_delivered(limit).await;
    let viewer = viewer(&relay, limits()).await;

    relay.fail_to_send_blob(Some(BlobHash::from(new_bundle)));
    let (_, failed) = Page::open_tool_of(&marta, &viewer, made_up).await;
    assert_eq!(failed["kind"], "failed", "{failed}");
    let reason = failed["reason"].as_str().unwrap();
    assert!(reason.contains("could not be fetched"), "{reason}");
    assert_eq!(viewer.open_tools.open_count(), 0);

    relay.fail_to_send_blob(None);
    let (_page, ready) = Page::open_tool_of(&marta, &viewer, made_up).await;
    assert!(page_shown(&viewer, &ready).await.contains("Nova"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_made_up_version_waits_little_for_a_relay_that_does_not_answer() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let made_up = share_made_up_version(&marta).await;
    let limit = Duration::from_secs(20);
    marta.node.close_once_delivered(limit).await;
    let limits = Limits {
        versions_timeout: Duration::from_secs(40),
        ..limits()
    };
    let viewer = viewer(&relay, limits).await;
    let (page, ready) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    drop(page);
    close_unwatched_tool(&viewer).await;
    relay.delay_listing_changes(Duration::from_secs(120));

    let asked = std::time::Instant::now();
    let (_page, ready) = Page::open_tool_of(&marta, &viewer, made_up).await;
    assert!(page_shown(&viewer, &ready).await.contains("Compra"));
    let waited = asked.elapsed();
    assert!(waited < Duration::from_secs(20), "waited {waited:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_just_published_is_waited_for_though_older_ones_are_here() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let viewer = viewer(&relay, limits()).await;
    let (page, ready) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert!(page_shown(&viewer, &ready).await.contains("Compra"));
    drop(page);
    close_unwatched_tool(&viewer).await;

    let new = list_showing(&marta.credentials, "<h1>Nova</h1>");
    let new_bundle = new.bundle().hash();
    let versions = marta.node.versions();
    versions
        .publish_new_version(new.bundle().clone())
        .await
        .unwrap();
    marta.node.blobs().upload_bundle(new_bundle).await.unwrap();
    // Closed, so that only the relay can hand it over.
    let limit = Duration::from_secs(20);
    marta.node.close_once_delivered(limit).await;
    relay.delay_listing_changes(Duration::from_secs(4));

    let (_page, ready) = Page::open_tool_of(&marta, &viewer, new_bundle).await;
    assert!(page_shown(&viewer, &ready).await.contains("Nova"));
}

async fn publish_showing(marta: &Martas, page: &str) -> BundleHash {
    let new = list_showing(&marta.credentials, page);
    let versions = marta.node.versions();
    versions
        .publish_new_version(new.bundle().clone())
        .await
        .unwrap();
    let bundle = new.bundle().hash();
    marta.node.blobs().upload_bundle(bundle).await.unwrap();
    bundle
}

async fn closed_with(page: &mut Page) -> Option<u16> {
    let closing = async {
        loop {
            match page.socket.next().await {
                Some(Ok(Message::Close(frame))) => return frame.map(|frame| frame.code.into()),
                Some(Ok(_)) => {}
                _ => return None,
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(60), closing)
        .await
        .expect("the socket closed in time")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_link_shows_its_version_while_others_look_at_the_one_before() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let viewer = viewer(&relay, Limits::default()).await;
    let (mut before, ready) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert!(page_shown(&viewer, &ready).await.contains("Compra"));

    let new_bundle = publish_showing(&marta, "<h1>Nova</h1>").await;
    let (_page, ready) = Page::open_tool_of(&marta, &viewer, new_bundle).await;
    assert!(page_shown(&viewer, &ready).await.contains("Nova"));
    assert_eq!(closed_with(&mut before).await, Some(NEWER_VERSION));
    let (_page, ready) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert!(page_shown(&viewer, &ready).await.contains("Nova"));
    assert_eq!(viewer.open_tools.open_count(), 1);
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_left_open_moves_to_a_new_version() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let viewer = viewer(&relay, Limits::default()).await;
    let (mut page, ready) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert!(page_shown(&viewer, &ready).await.contains("Compra"));

    publish_showing(&marta, "<h1>Nova</h1>").await;
    assert_eq!(closed_with(&mut page).await, Some(NEWER_VERSION));
    assert!(page_shown(&viewer, &ready).await.contains("Nova"));
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_made_up_version_opens_an_older_one_when_the_newest_is_refused() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let blobs = marta.node.blobs();
    let all_blobs = blobs.blobs_of_every_tool();
    let broken = list_showing(&marta.credentials, "<h1>Trencada</h1>");
    let made_up = list_showing(&marta.credentials, "<h1>Inventada</h1>");
    let mut kept = Vec::new();
    for tool in [&broken, &made_up] {
        kept.push(all_blobs.put_bundle(tool.bundle()).await.unwrap());
        blobs.upload_bundle(tool.bundle().hash()).await.unwrap();
    }
    let not_its_rules = RulesHash::from([9; 32]);
    marta
        .node
        .versions()
        .publish_version_with_bundle(broken.bundle().hash(), not_its_rules)
        .await
        .unwrap();
    let limit = Duration::from_secs(20);
    marta.node.wait_until_relay_has_everything(limit).await;

    let viewer = viewer(&relay, limits()).await;
    let (_page, ready) = Page::open_tool_of(&marta, &viewer, made_up.bundle().hash()).await;
    assert!(page_shown(&viewer, &ready).await.contains("Compra"));
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_nobody_looked_at_for_long_is_let_go() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let limits = Limits {
        delete_data_after: Duration::ZERO,
        ..limits()
    };
    let viewer = viewer(&relay, limits).await;
    let (page, ready) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");

    viewer.open_tools.delete_tools_not_viewed_lately().await;
    assert_eq!(viewer.open_tools.open_count(), 1);

    drop(page);
    until("the tool closes", async || {
        viewer.open_tools.close_idle().await;
        (viewer.open_tools.open_count() == 0).then_some(())
    })
    .await;
    viewer.open_tools.delete_tools_not_viewed_lately().await;
    let networks = viewer._dir.path().join("networks");
    assert_eq!(std::fs::read_dir(networks).unwrap().count(), 0);

    let (_, ready) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_query_runs_for_whoever_looks_and_a_mutation_needs_the_app() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let limits = Limits {
        topics_per_page: 1,
        ..limits()
    };
    let viewer = viewer(&relay, limits).await;
    let (mut page, _) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;

    let texts_of = |key: &str| json!(["texts", { "key": key }]);
    let expected = json!({
        "output": { "texts": ["pomes"], "me": null },
        "reads": [{ "kind": "topic", "topicId": marta.items }],
    });
    wait_until(async || page.value("query", texts_of("")).await == expected).await;

    let too_many = page.call("query", texts_of("another")).await;
    assert!(
        too_many["error"]
            .as_str()
            .unwrap()
            .contains("more than 1 topics")
    );
    let written = page.call("mutate", json!(["add", {}, []])).await;
    assert_eq!(written["needsApp"], true);
}

async fn wait_until(mut done: impl AsyncFnMut() -> bool) {
    tokio::time::timeout(Duration::from_secs(30), async {
        while !done().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("it happened in time");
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
    let (mut page, _) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    for key in ["a", "b", "a"] {
        page.read("topic", json!(["items", key])).await;
    }
    let refused = page.ask("topic", json!(["items", "c"])).await;
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("more than 2 topics")
    );

    let (mut other, _) = Page::open_tool_of(&marta, &viewer, marta.bundle).await;
    other.read("topic", json!(["items", "c"])).await;
    marta.node.close().await;
}

async fn wait_for_ready(viewer: &Viewer, code: InviteCode) -> Page {
    let (page, ready) = Page::open(viewer, code).await;
    assert_eq!(ready["kind"], "ready", "{ready}");
    page
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_that_was_reset_shows_a_tool_that_is_still_open_no_more() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let limits = Limits {
        check_link_every: Duration::from_millis(200),
        ..Limits::default()
    };
    let viewer = viewer(&relay, limits).await;
    let old = marta.invites_to(&viewer, marta.bundle).await;
    let mut looking = wait_for_ready(&viewer, old).await;

    let links = marta.links_at(&viewer);
    let linked = marta.linked_by(marta.node.author());
    let reset = links.reset_invite_link(&linked, &marta.bundle).await;
    let new = reset.unwrap().expect("it is her tool");

    assert_eq!(closed_with(&mut looking).await, Some(LINK_LEADS_NOWHERE));
    assert_eq!(viewer.open_tools.open_count(), 1);
    let (_, told) = Page::open(&viewer, old).await;
    assert_eq!(told, json!({ "kind": "linkLeadsNowhere" }));
    wait_for_ready(&viewer, new).await;
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_someone_else_made_to_the_tool_leads_nowhere() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let viewer = viewer(&relay, limits()).await;
    let joan = Author::fictional("joan");
    let links = viewer.links.from_device(joan);
    let linked = marta.linked_by(joan);
    let published = links.publish_invite_link(&linked, &marta.bundle).await;
    let joans = published.unwrap().expect("it is a link of his own");

    let (_, told) = Page::open(&viewer, joans).await;

    assert_eq!(told, json!({ "kind": "linkLeadsNowhere" }));
    assert_eq!(viewer.open_tools.open_count(), 0);
    marta.node.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_that_can_not_be_checked_shows_nothing_new_and_keeps_what_is_shown() {
    let relay = MemRelay::default();
    let marta = marta_shares(&relay, true).await;
    let limits = Limits {
        check_link_every: Duration::from_millis(100),
        ..Limits::default()
    };
    let viewer = viewer(&relay, limits).await;
    let code = marta.invites_to(&viewer, marta.bundle).await;
    let mut looking = wait_for_ready(&viewer, code).await;

    viewer.links.fail(true);

    let (_, told) = Page::open(&viewer, code).await;
    assert_eq!(told["kind"], "failed", "{told}");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(looking.read("me", json!([])).await, Value::Null);
    marta.node.close().await;
}

//! Devices for tests: each with its own folder, personal space, blobs and
//! tools, all reaching one mailbox server running in the test. And what
//! tests do with them: write to a tool, wait for what was written, hand in
//! the edited bundle a coding agent would.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{Value, json};
use tool::{Tool, ToolBundle};

use super::{Tools, ToolsParts, write};
use crate::{
    app_node::{AppNode, ToolRecord},
    blobs::Blobs,
    filesystem::FileSystem,
    sharing::Sharing,
};

/// The files of a small shopping list: `add-item` needs some text, and
/// `remove-item` must name an item that exists.
pub fn shopping_list(name: &str) -> BTreeMap<String, Vec<u8>> {
    let manifest = format!(r#"{{ "name": "{name}", "icon": "icon.svg" }}"#);
    [
        ("manifest.json", manifest.as_str()),
        ("icon.svg", "<svg/>"),
        ("index.html", "<h1>Hola</h1>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"] }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
        (
            "topics/items/ops/remove-item/schema.json",
            r#"{ "type": "object", "required": ["item"] }"#,
        ),
        (
            "topics/items/ops/remove-item/validate.js",
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }",
        ),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect()
}

pub fn compile(files: BTreeMap<String, Vec<u8>>) -> Tool {
    ToolBundle::new(files).unwrap().compile().unwrap()
}

/// A small tool written into the tools folder, as if installed, without a
/// record or a topic.
pub(crate) fn installed_for_tests(files: &FileSystem, name: &str) -> String {
    write(files, &compile(shopping_list(name))).unwrap()
}

/// A mailbox server for the test, at the URL it gives.
pub async fn mailbox() -> (tempfile::TempDir, String) {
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
    // Up once it answers.
    let http = reqwest::Client::new();
    for _ in 0..100 {
        if http.get(format!("{url}/health")).send().await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    (dir, url)
}

pub struct Device {
    _folder: tempfile::TempDir,
    pub files: FileSystem,
    pub node: Arc<AppNode>,
    pub sharing: Sharing,
    pub tools: Tools,
    /// The tools whose open interface was told a newer version is ready.
    pub announced: Arc<Mutex<Vec<String>>>,
}

impl Device {
    pub async fn new(mailbox_url: &str) -> Device {
        let (folder, files) = FileSystem::temporary();
        let node = Arc::new(
            AppNode::open(files.credentials().unwrap(), &files.node_dir().unwrap())
                .await
                .unwrap(),
        );
        let blobs = Blobs::open(&files.blob_store_dir()).await.unwrap();
        let sharing = Sharing::new(
            node.endpoint().await.unwrap(),
            blobs.clone(),
            Some(mailbox_url.to_string()),
        );
        let announced: Arc<Mutex<Vec<String>>> = Arc::default();
        let heard = announced.clone();
        let tools = Tools::new(ToolsParts {
            files: files.clone(),
            blobs,
            node: node.clone(),
            sharing: sharing.clone(),
            mailbox_url: Some(mailbox_url.to_string()),
            deliver_ephemeral: Arc::new(|_, _| {}),
            announce_update: Arc::new(move |tool_id| {
                heard.lock().unwrap().push(tool_id.to_string());
            }),
        });
        Device {
            _folder: folder,
            files,
            node,
            sharing,
            tools,
            announced,
        }
    }

    /// This device's key: the author of what it signs.
    pub fn author(&self) -> String {
        self.files.credentials().unwrap().verifying_key().to_hex()
    }

    /// Makes a tool from files that are nobody's yet: it becomes this
    /// device's.
    pub async fn create(&self, files: BTreeMap<String, Vec<u8>>) -> String {
        let zip = ToolBundle::new(files).unwrap().to_zip().unwrap();
        let checked = self.tools.check(zip).await.unwrap().unwrap();
        self.tools.install(checked).await.unwrap()
    }

    /// Installs the tool a link names.
    pub async fn install_link(&self, link: &str) -> String {
        let zip = self
            .sharing
            .fetch(&crate::links::hash_in(link).unwrap())
            .await
            .unwrap();
        let checked = self.tools.check(zip).await.unwrap().unwrap();
        self.tools.install(checked).await.unwrap()
    }

    /// The link that shares the tool as this device runs it.
    pub async fn share(&self, tool_id: &str) -> String {
        crate::links::share_link(&self.tools.share(tool_id).await.unwrap())
    }

    pub async fn close(&self) {
        for record in self.tools.recorded() {
            self.tools.close(&record.tool_id).await;
        }
        self.node.close().await;
    }
}

/// How long a test waits for something to reach another device.
pub const PATIENCE: Duration = Duration::from_secs(60);

pub async fn until<T>(what: &str, mut check: impl AsyncFnMut() -> Option<T>) -> T {
    tokio::time::timeout(PATIENCE, async {
        loop {
            if let Some(done) = check().await {
                return done;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting until {what}"))
}

pub fn record(device: &Device, tool_id: &str) -> ToolRecord {
    device.tools.record(tool_id).expect("the tool is installed")
}

/// Every `add-item` the tool's interface reads, as `(author, text)`, sorted.
/// Leaves the tool open.
pub async fn items(device: &Device, tool_id: &str) -> Vec<(String, String)> {
    let node = device.tools.open(tool_id).await.unwrap();
    let topic = node.topic("items", "").await.unwrap();
    let mut items: Vec<(String, String)> = node
        .store()
        .logs(&topic.id)
        .unwrap()
        .into_iter()
        .flat_map(|log| log.ops)
        .filter(|op| op.op_type == "add-item")
        .map(|op| {
            (
                op.author,
                op.payload["text"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    items.sort();
    items
}

/// Writes an item, once the author's version has reached the device. Leaves
/// the tool open.
pub async fn add(device: &Device, tool_id: &str, payload: Value) -> Result<String, String> {
    let node = device.tools.open(tool_id).await.unwrap();
    let topic = node.topic("items", "").await.unwrap();
    until("the tool can be written to", async || {
        node.store().can_write().unwrap().then_some(())
    })
    .await;
    node.publish(&topic.id, "add-item", payload)
        .await
        .map_err(|error| error.to_string())
}

pub async fn add_item(device: &Device, tool_id: &str, text: &str) {
    add(device, tool_id, json!({ "text": text })).await.unwrap();
}

pub fn sorted(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut expected: Vec<(String, String)> = expected
        .iter()
        .map(|(author, text)| (author.to_string(), text.to_string()))
        .collect();
    expected.sort();
    expected
}

/// Waits until the tool's interface reads exactly these items on the device.
/// Leaves the tool open.
pub async fn until_items(device: &Device, tool_id: &str, expected: &[(&str, &str)]) {
    let expected = sorted(expected);
    until("the list has what was written", async || {
        (items(device, tool_id).await == expected).then_some(())
    })
    .await;
}

pub fn bundle(files: BTreeMap<String, Vec<u8>>) -> ToolBundle {
    ToolBundle::new(files).unwrap()
}

/// What a coding agent would hand back after "make the title say Llista".
pub fn restyled(name: &str) -> BTreeMap<String, Vec<u8>> {
    let mut files = shopping_list(name);
    files.insert("index.html".to_string(), b"<h1>Llista</h1>".to_vec());
    files
}

/// What a coding agent would hand back after "items need a quantity".
pub fn with_quantities(name: &str) -> BTreeMap<String, Vec<u8>> {
    let mut files = shopping_list(name);
    files.insert(
        "topics/items/ops/add-item/schema.json".to_string(),
        br#"{ "type": "object", "required": ["text", "quantity"] }"#.to_vec(),
    );
    files.insert(
        "topics/items/ops/add-item/validate.js".to_string(),
        b"export function validate(op) { return op.payload.text.trim().length > 0 && op.payload.quantity > 0; }"
            .to_vec(),
    );
    files
}

pub async fn file_of(device: &Device, tool_id: &str, path: &str) -> String {
    let tool = device.tools.get(tool_id).await.unwrap();
    String::from_utf8(tool.files()[path].clone()).unwrap()
}

/// Opens the tool, as someone using it would, until a newer version is ready
/// for it, then closes it: it moves to the version. Gives the hash of the
/// bundle it now runs.
pub async fn reopen_on_newer_version(device: &Device, tool_id: &str) -> tool::BundleHash {
    let before = record(device, tool_id).bundle_hash;
    device.tools.open(tool_id).await.unwrap();
    until("a newer version is ready", async || {
        device
            .announced
            .lock()
            .unwrap()
            .iter()
            .any(|announced| announced == tool_id)
            .then_some(())
    })
    .await;
    device.tools.close(tool_id).await;
    let after = record(device, tool_id).bundle_hash;
    assert_ne!(after, before, "the tool moved to the newer version");
    device.announced.lock().unwrap().clear();
    after
}

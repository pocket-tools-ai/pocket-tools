//! Devices for tests: each with its own folder, personal space, blobs and
//! tools, all reaching one relay held in memory. And what
//! tests do with them: write to a tool, wait for what was written, hand in
//! the edited bundle a coding agent would.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use futures::{Stream, StreamExt};
use serde_json::{Value, json};
use tool::{Author, NetworkId, OpHash, ToolBundle};

use super::Tools;
use crate::{
    app_node::{AppNode, ToolRecord},
    changed::Changed,
    filesystem::FileSystem,
    sharing::Sharing,
};

/// Hears what `changes` tells until it has told each of `expected`.
pub async fn told(changes: &mut (impl Stream<Item = Vec<Changed>> + Unpin), expected: &[Changed]) {
    let mut heard = Vec::new();
    let hearing = async {
        while !expected.iter().all(|change| heard.contains(change)) {
            let changed = changes.next().await;
            heard.extend(changed.expect("it tells for as long as the tools are"));
        }
    };
    if tokio::time::timeout(PATIENCE, hearing).await.is_err() {
        panic!("{expected:?} were never all told, only {heard:?}");
    }
}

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
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item.type === 'add-item'; }",
        ),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
    .collect()
}

pub use tool_node::testing::MemRelay;

pub struct Device {
    _folder: tempfile::TempDir,
    pub files: FileSystem,
    pub node: Arc<AppNode>,
    pub blobs: tool_node::Blobs,
    pub sharing: Sharing,
    pub tools: Tools,
}

impl Device {
    pub async fn new(relay: &MemRelay) -> Device {
        let (folder, files) = FileSystem::temporary();
        let node = Arc::new(
            AppNode::open(files.credentials().unwrap(), &files.node_dir().unwrap())
                .await
                .unwrap(),
        );
        let blobs = tool_node::Blobs::open(&files.blob_store_dir())
            .await
            .unwrap();
        let relays = relay.relays();
        let sharing = Sharing::new(blobs.clone(), Some(relays.blobs.clone()));
        // Devices in a test reach each other on this computer, without an
        // iroh relay, and nobody shows what their tools' networks say.
        let notified =
            crate::notifications::NotifiedOperations::open(&files.notified_operations_path())
                .await
                .unwrap();
        let (tools, _) = Tools::new(
            files.clone(),
            blobs.clone(),
            node.clone(),
            Some(relays),
            None,
            notified,
        );
        Device {
            _folder: folder,
            files,
            node,
            blobs,
            sharing,
            tools,
        }
    }

    /// This device's key: the author of what it signs.
    pub fn author(&self) -> Author {
        tool_node::author(&self.files.credentials().unwrap().verifying_key())
    }

    /// Makes a tool from files that are nobody's: it is this device's.
    pub async fn create(&self, files: BTreeMap<String, Vec<u8>>) -> NetworkId {
        let checked = self
            .tools
            .check(ToolBundle::new(files).unwrap())
            .await
            .unwrap()
            .unwrap();
        self.tools.install(checked).await.unwrap()
    }

    /// Installs the tool a link names.
    pub async fn install_link(&self, link: &str) -> NetworkId {
        let bundle = self
            .sharing
            .fetch(crate::links::link_in(link).unwrap().bundle)
            .await
            .unwrap();
        let checked = self.tools.check(bundle).await.unwrap().unwrap();
        self.tools.install(checked).await.unwrap()
    }

    /// The link that shares the tool as this device runs it.
    pub async fn share(&self, tool_id: NetworkId) -> String {
        crate::links::share_link(&self.tools.share(tool_id).await.unwrap(), None)
    }

    pub async fn close(&self) {
        for record in self.tools.recorded() {
            self.tools.close(record.network_id).await;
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

pub fn record(device: &Device, tool_id: NetworkId) -> ToolRecord {
    device.tools.record(tool_id).unwrap()
}

/// The node of the tool, as it is if the tool is open, or opened: which
/// moves it to the author's newest version if it can.
async fn opened(device: &Device, tool_id: NetworkId) -> Arc<tool_node::ToolNode> {
    match device.tools.node(tool_id).await {
        Ok(node) => node,
        Err(_) => device.tools.open(tool_id).await.unwrap(),
    }
}

/// Every `add-item` the tool's interface reads, as `(author, text)`, sorted.
/// Leaves the tool open.
pub async fn items(device: &Device, tool_id: NetworkId) -> Vec<(Author, String)> {
    let node = opened(device, tool_id).await;
    let topic = node.topic("items", "").await.unwrap();
    let mut items: Vec<(Author, String)> = tool_node::testing::ops_in(&node, topic.id())
        .into_iter()
        .filter(|op| op.written.op_type == "add-item")
        .map(|op| {
            (
                op.written.author,
                op.written.payload["text"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect();
    items.sort();
    items
}

/// Writes an item, once the author's version has reached the device. Leaves
/// the tool open.
pub async fn add(device: &Device, tool_id: NetworkId, payload: Value) -> Result<OpHash, String> {
    let node = opened(device, tool_id).await;
    let topic = node.topic("items", "").await.unwrap();
    until("the tool can be written to", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    topic
        .publish("add-item", payload, Vec::new())
        .await
        .map_err(|error| error.to_string())
}

pub async fn add_item(device: &Device, tool_id: NetworkId, text: &str) {
    add(device, tool_id, json!({ "text": text })).await.unwrap();
}

pub fn sorted(expected: &[(Author, &str)]) -> Vec<(Author, String)> {
    let mut expected: Vec<(Author, String)> = expected
        .iter()
        .map(|(author, text)| (*author, text.to_string()))
        .collect();
    expected.sort();
    expected
}

/// Waits until the tool's interface reads exactly these items on the device.
/// Leaves the tool open.
pub async fn until_items(device: &Device, tool_id: NetworkId, expected: &[(Author, &str)]) {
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

pub async fn file_of(device: &Device, tool_id: NetworkId, path: &str) -> String {
    let tool = device.tools.get(tool_id).await.unwrap();
    String::from_utf8(tool.files()[path].clone()).unwrap()
}

/// Opens and closes the tool, as someone using it would, until it opens on
/// a newer version. Gives the hash of the bundle it now runs.
pub async fn reopen_on_newer_version(device: &Device, tool_id: NetworkId) -> tool::BundleHash {
    let before = record(device, tool_id).bundle_hash;
    until("the tool opens on a newer version", async || {
        device.tools.open(tool_id).await.unwrap();
        // Time for the author's versions to arrive, for the next time.
        tokio::time::sleep(Duration::from_millis(500)).await;
        device.tools.close(tool_id).await;
        let after = record(device, tool_id).bundle_hash;
        (after != before).then_some(after)
    })
    .await
}

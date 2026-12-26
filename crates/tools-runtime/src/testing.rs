//! Devices for tests: each with its own folder and tools, all reaching one relay held in memory. And what
//! tests do with them: write to a tool, wait for what was written, hand in
//! the edited bundle a coding agent would.

use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

use futures::{Stream, StreamExt};
use serde_json::{Value, json};
use tool::{Author, BundleHash, NetworkId, OpHash, ToolBundle, testing::TestTool};

pub use crate::personal_space::ToolRecord;
use crate::{DataFolder, PublishedCheck, ToolsChange, ToolsRuntime};

/// Hears what `changes` tells until it has told each of `expected`.
pub async fn told(
    changes: &mut (impl Stream<Item = Vec<ToolsChange>> + Unpin),
    expected: &[ToolsChange],
) {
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
pub fn shopping_list() -> TestTool {
    TestTool::new()
        .name("Compra")
        .ui("index.html", "<h1>Hola</h1>")
        .public_topic("items")
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "required": ["text"] }"#,
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        )
        .op(
            "items",
            "remove-item",
            r#"{ "type": "object", "required": ["item"] }"#,
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item.type === 'add-item'; }",
        )
}

pub use tool_node::testing::MemRelay;

pub struct Device {
    _folder: tempfile::TempDir,
    data_folder: DataFolder,
    pub tools: ToolsRuntime,
}

impl Device {
    pub async fn new(relay: &MemRelay) -> Device {
        let folder = tempfile::tempdir().unwrap();
        let data_folder = DataFolder::new(folder.path().into()).unwrap();
        // Devices in a test reach each other on this computer, without an
        // iroh relay, and nobody shows what their tools' networks say.
        let (tools, _) = ToolsRuntime::open_in(data_folder.clone(), Some(relay.relays()), None)
            .await
            .unwrap();
        Device {
            _folder: folder,
            data_folder,
            tools,
        }
    }

    /// This device's key: the author of what it signs.
    pub fn author(&self) -> Author {
        tool_node::author(&self.data_folder.credentials().unwrap().verifying_key())
    }

    /// Makes a tool called Compra from files that are nobody's: it is this
    /// device's.
    pub async fn create(&self, files: TestTool) -> NetworkId {
        let first_version = self
            .tools
            .add_genesis_by_this_device(files.bundle())
            .unwrap();
        self.tools.create_tool(first_version).await.unwrap()
    }

    /// Installs a tool someone shared, by the hash of its bundle.
    pub async fn install_shared(&self, bundle: BundleHash) -> NetworkId {
        let bundle = self.tools.fetch_shared_bundle(bundle).await.unwrap();
        match self.tools.check_published(bundle).await.unwrap() {
            PublishedCheck::Published(tool) => self.tools.install_published(tool).await.unwrap(),
            PublishedCheck::AlreadyInstalled(tool_id) => panic!("{tool_id} is installed already"),
        }
    }

    /// Shares the tool as this device runs it; gives the hash of its bundle.
    pub async fn share(&self, tool_id: NetworkId) -> BundleHash {
        self.tools.share(tool_id).await.unwrap()
    }

    /// Where the device stores the network of each tool.
    pub fn network_dirs(&self) -> Vec<PathBuf> {
        let Ok(networks) = std::fs::read_dir(self.data_folder.networks_dir()) else {
            return Vec::new();
        };
        let mut dirs: Vec<PathBuf> = networks.map(|entry| entry.unwrap().path()).collect();
        dirs.sort();
        dirs
    }

    pub async fn close(&self) {
        for record in self.tools.tool_records() {
            self.tools.close(record.network_id).await;
        }
        self.tools.shut_down().await;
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
    device.tools.tool_record(tool_id).unwrap()
}

/// The node of the tool, as it is if the tool is open, or opened.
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
    let topic = node.subscribe_to_public_topic("items", "").await.unwrap();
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
    let topic = node.subscribe_to_public_topic("items", "").await.unwrap();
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
pub fn restyled() -> TestTool {
    shopping_list().ui("index.html", "<h1>Llista</h1>")
}

/// What a coding agent would hand back after "items need a quantity".
pub fn with_quantities() -> TestTool {
    shopping_list()
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "required": ["text", "quantity"] }"#,
            b"export function validate(op) { return op.payload.text.trim().length > 0 && op.payload.quantity > 0; }",
        )
}

/// What the tool's page says, as the device runs it.
pub async fn page_of(device: &Device, tool_id: NetworkId) -> String {
    let tool = device.tools.get(tool_id).await.unwrap();
    let page = tool.ui_file("index.html").unwrap();
    String::from_utf8(page.to_vec()).unwrap()
}

/// Opens and closes the tool, as someone using it would, until it moves to
/// a newer version. Gives the hash of the bundle it now runs.
pub async fn reopen_on_newer_version(device: &Device, tool_id: NetworkId) -> tool::BundleHash {
    let before = record(device, tool_id).bundle_hash;
    until("the tool moves to a newer version", async || {
        device.tools.open(tool_id).await.unwrap();
        device.tools.move_to_newest_version(tool_id).await.unwrap();
        // Time for the author's versions to arrive, for the next time.
        tokio::time::sleep(Duration::from_millis(500)).await;
        device.tools.close(tool_id).await;
        let after = record(device, tool_id).bundle_hash;
        (after != before).then_some(after)
    })
    .await
}

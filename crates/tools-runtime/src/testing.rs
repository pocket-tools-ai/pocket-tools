use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use futures::{Stream, StreamExt};
use serde_json::{Value, json};
use tool::{Author, BundleHash, OpHash, ToolBundle, ToolId, testing::TestTool};

pub use crate::personal_space::ToolRecord;
use tokio::sync::mpsc::UnboundedReceiver;
use tool_node::ChangeRequestNews;

use crate::{
    AvatarChange, DataFolder, PublishedCheck, ToolEvent, ToolEventKind, ToolsChange, ToolsRuntime,
};
pub use tool_node::testing::until;

pub async fn wait_for_changes(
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
    if tokio::time::timeout(Duration::from_secs(60), hearing)
        .await
        .is_err()
    {
        panic!("{expected:?} were never all told, only {heard:?}");
    }
}

pub fn shopping_list() -> TestTool {
    TestTool::new()
        .name("Compra")
        .ui("index.html", "<h1>Hola</h1>")
        .open_topic("items")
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
pub use tool_relay::testing::MemInviteLinks;

pub struct Device {
    _folder: tempfile::TempDir,
    data_folder: DataFolder,
    pub invite_links: MemInviteLinks,
    pub tools: ToolsRuntime,
    tool_events: std::sync::Mutex<UnboundedReceiver<ToolEvent>>,
}

impl Device {
    pub async fn new(relay: &MemRelay) -> Device {
        Device::reaching(relay, |author| MemInviteLinks::of_device(author)).await
    }

    /// Someone else's, that reaches the same invite links.
    pub async fn another_device(&self, relay: &MemRelay) -> Device {
        Device::reaching(relay, |author| self.invite_links.from_device(author)).await
    }

    async fn reaching(relay: &MemRelay, links_of: impl FnOnce(Author) -> MemInviteLinks) -> Device {
        let folder = tempfile::tempdir().unwrap();
        let data_folder = DataFolder::new(folder.path().into()).unwrap();
        // No iroh relay: devices in a test reach each other on this computer.
        let credentials = data_folder.credentials().unwrap();
        let invite_links = links_of(tool_node::author(&credentials.verifying_key()));
        let (tools, tool_events) = ToolsRuntime::open_in(
            data_folder.clone(),
            Some(relay.relays()),
            Some(Arc::new(invite_links.clone())),
            None,
        )
        .await
        .unwrap();
        Device {
            _folder: folder,
            data_folder,
            invite_links,
            tools,
            tool_events: std::sync::Mutex::new(tool_events),
        }
    }

    /// What a runtime knows of the versions as it starts: nothing until it
    /// reads each tool's. A runtime can't open on the same folder again in the
    /// same process, so this stands in for the app starting again.
    pub async fn as_if_started_again(&self) {
        for record in self.tools.tool_records() {
            self.tools.close_and_wait(record.tool_id()).await;
        }
        self.tools.forget_known_versions();
    }

    /// What the runtime told of change requests since this was last asked.
    pub fn change_request_news(&self) -> Vec<ChangeRequestNews> {
        let mut events = self.tool_events.lock().unwrap();
        let mut news = Vec::new();
        while let Ok(ToolEvent { kind, .. }) = events.try_recv() {
            if let ToolEventKind::ChangeRequestNews(told) = kind {
                news.push(told);
            }
        }
        news
    }

    /// From then on, `change_request_news` tells nothing.
    pub fn take_tool_events(&self) -> UnboundedReceiver<ToolEvent> {
        let (_, nothing) = tokio::sync::mpsc::unbounded_channel();
        std::mem::replace(&mut *self.tool_events.lock().unwrap(), nothing)
    }

    pub fn author(&self) -> Author {
        tool_node::author(&self.data_folder.credentials().unwrap().verifying_key())
    }

    /// What the person goes by in the app.
    pub async fn set_name(&self, name: &str) {
        self.tools
            .create_identity_tool_once(shipped_identity_bundle())
            .await
            .unwrap();
        let saving = self.tools.save_identity(name, AvatarChange::LeftAsItWas);
        saving.await.unwrap();
    }

    pub async fn create(&self, files: TestTool) -> ToolId {
        let first_version = self
            .tools
            .add_genesis_by_this_device(files.bundle())
            .unwrap();
        self.tools.create_tool(first_version).await.unwrap()
    }

    pub async fn install_shared(&self, bundle: BundleHash) -> ToolId {
        let bundle = self.tools.fetch_shared_bundle(bundle).await.unwrap();
        match self.tools.check_published(bundle).await.unwrap() {
            PublishedCheck::Published(tool) => self.tools.install(tool).await.unwrap(),
            PublishedCheck::AlreadyInstalled(tool_id) => panic!("{tool_id} is installed already"),
        }
    }

    pub async fn share(&self, tool_id: ToolId) -> BundleHash {
        self.tools.upload_installed_version(tool_id).await.unwrap()
    }

    pub fn network_dirs(&self) -> Vec<PathBuf> {
        let Ok(networks) = std::fs::read_dir(self.data_folder.networks_dir()) else {
            return Vec::new();
        };
        let mut dirs: Vec<PathBuf> = networks.map(|entry| entry.unwrap().path()).collect();
        dirs.sort();
        dirs
    }

    /// As if an earlier version of the app had taken it, which it still made a tool for.
    pub async fn run_unchecked(&self, tool_id: ToolId, version: &ToolBundle) {
        self.tools.run_unchecked(tool_id, version).await;
    }

    pub async fn close(&self) {
        for record in self.tools.tool_records() {
            self.tools.close(record.tool_id()).await;
        }
        self.tools.shut_down().await;
    }
}

/// Publishes and runs `files`, which don't compile, as an earlier version of the app may have.
pub async fn break_installed(device: &Device, tool_id: ToolId, files: TestTool) -> ToolBundle {
    let running = device.tools.compiled_tool(tool_id).await.unwrap();
    let broken = files.bundle().as_version_after(&running);
    assert!(broken.clone().compile().is_err(), "it is not broken");
    device.run_unchecked(tool_id, &broken).await;
    let publishing = device.tools.with_node(running, async |node| {
        node.versions()
            .publish_version_with_bundle(broken.hash(), broken.rules_hash())
            .await
            .unwrap();
    });
    publishing.await.unwrap();
    broken
}

pub fn record(device: &Device, tool_id: ToolId) -> ToolRecord {
    device.tools.tool_record(tool_id).unwrap()
}

async fn open_node(device: &Device, tool_id: ToolId) -> Arc<tool_node::ToolNode> {
    match device.tools.node_of_open_tool(tool_id).await {
        Ok(node) => node,
        Err(_) => device.tools.open(tool_id).await.unwrap(),
    }
}

/// As `(author, text)`, sorted. Leaves the tool open.
pub async fn read_items(device: &Device, tool_id: ToolId) -> Vec<(Author, String)> {
    let node = open_node(device, tool_id).await;
    let topic = node.subscribe_to_open_topic("items", "").await.unwrap();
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

/// Waits for the author's version to arrive first. Leaves the tool open.
pub async fn try_add_item(
    device: &Device,
    tool_id: ToolId,
    payload: Value,
) -> Result<OpHash, String> {
    let node = open_node(device, tool_id).await;
    let topic = node.subscribe_to_open_topic("items", "").await.unwrap();
    until("the tool can be written to", async || {
        node.versions().can_write().unwrap().then_some(())
    })
    .await;
    topic
        .publish("add-item", payload, Vec::new())
        .await
        .map_err(|error| error.to_string())
}

pub async fn add_item(device: &Device, tool_id: ToolId, text: &str) {
    try_add_item(device, tool_id, json!({ "text": text }))
        .await
        .unwrap();
}

pub fn sorted(expected: &[(Author, &str)]) -> Vec<(Author, String)> {
    let mut expected: Vec<(Author, String)> = expected
        .iter()
        .map(|(author, text)| (*author, text.to_string()))
        .collect();
    expected.sort();
    expected
}

/// Leaves the tool open.
pub async fn until_items(device: &Device, tool_id: ToolId, expected: &[(Author, &str)]) {
    let expected = sorted(expected);
    until("the list has what was written", async || {
        (read_items(device, tool_id).await == expected).then_some(())
    })
    .await;
}

pub fn bundle(files: BTreeMap<String, Vec<u8>>) -> ToolBundle {
    ToolBundle::new(files).unwrap()
}

pub fn restyled() -> TestTool {
    shopping_list().ui("index.html", "<h1>Llista</h1>")
}

pub fn with_quantities() -> TestTool {
    shopping_list()
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "required": ["text", "quantity"] }"#,
            b"export function validate(op) { return op.payload.text.trim().length > 0 && op.payload.quantity > 0; }",
        )
}

fn add_files_in(dir: &Path, root: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            add_files_in(&path, root, files);
        } else {
            let name = path.strip_prefix(root).unwrap().to_str().unwrap();
            files.insert(name.to_string(), std::fs::read(&path).unwrap());
        }
    }
}

pub fn shipped_identity_files() -> BTreeMap<String, Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../identity");
    let mut files = BTreeMap::new();
    add_files_in(&root, &root, &mut files);
    files
}

pub fn shipped_identity_bundle() -> ToolBundle {
    ToolBundle::new(shipped_identity_files()).unwrap()
}

pub async fn page_of(device: &Device, tool_id: ToolId) -> String {
    let tool = device.tools.compiled_tool(tool_id).await.unwrap();
    let page = tool.ui_file("index.html").unwrap();
    String::from_utf8(page.to_vec()).unwrap()
}

pub async fn reopen_on_newer_version(device: &Device, tool_id: ToolId) -> tool::BundleHash {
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

// Each test file uses a different part of these.
#![allow(dead_code)]

#[path = "../../../tool-store/tests/fixtures/mod.rs"]
mod store;

pub use store::*;

/// Opens the shopping list `author` made on the device with these
/// credentials. The author's own device publishes the list's first version,
/// as it does when a tool is created.
pub async fn open_list(
    dir: &std::path::Path,
    credentials: &tool_node::Credentials,
    author: &tool_node::Credentials,
) -> tool_node::ToolNode {
    open_list_through(dir, credentials, author, None).await
}

/// As `open_list`, kept in step with `relays`.
pub async fn open_list_through(
    dir: &std::path::Path,
    credentials: &tool_node::Credentials,
    author: &tool_node::Credentials,
    relays: Option<tool_node::Relays>,
) -> tool_node::ToolNode {
    let author = key_of(author);
    let tool = list_tool_of(author, "");
    let rules = tool.rules_hash();
    let blobs = blobs_in(dir).await;
    // As on a device that has the tool installed.
    let (bundle, _kept) = blobs.put_bundle(tool.bundle()).await.unwrap();
    blobs
        .keep_running_bundle(tool.network_id(), bundle)
        .await
        .unwrap();
    let node = tool_node::ToolNode::open(tool_node::ToolNodeConfig {
        tool,
        credentials: credentials.clone(),
        blobs,
        relays,
        iroh_relay: None,
        dir: dir.to_path_buf(),
    })
    .await
    .unwrap();
    if node.author() == author && node.versions().list_versions().unwrap().is_empty() {
        node.versions()
            .publish_version_with_bundle(bundle, rules)
            .await
            .unwrap();
    }
    node
}

/// Who signs with these credentials.
pub fn key_of(credentials: &tool_node::Credentials) -> tool::Author {
    tool_node::author(&credentials.verifying_key())
}

static OPEN: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, tool_node::Blobs>>,
> = std::sync::LazyLock::new(Default::default);

/// The device's blobs, in `dir`: opened once, as the app does, since a store
/// is only open in one place at a time.
pub async fn blobs_in(dir: &std::path::Path) -> tool_node::Blobs {
    if let Some(open) = OPEN.lock().unwrap().get(dir) {
        return open.clone();
    }
    let blobs = tool_node::Blobs::open(&dir.join("blobs")).await.unwrap();
    set_device_blobs(dir, &blobs);
    blobs
}

pub fn set_device_blobs(dir: &std::path::Path, blobs: &tool_node::Blobs) {
    let mut open = OPEN.lock().unwrap();
    open.insert(dir.to_path_buf(), blobs.clone());
}

/// Waits until the author's version has reached the device, so it can write.
pub async fn until_writable(node: &tool_node::ToolNode) {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        while !node.versions().can_write().unwrap() {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the tool's version arrived in time")
}

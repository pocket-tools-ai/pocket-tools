// Each test file uses a different part of these.
#![allow(dead_code)]

#[path = "../../../tool-store/tests/fixtures/mod.rs"]
mod store;

pub use store::*;

pub const PRIVATE: tool::api::CreateGroupOptions = tool::api::CreateGroupOptions { private: true };
pub const PUBLIC: tool::api::CreateGroupOptions = tool::api::CreateGroupOptions { private: false };

pub async fn open_list(
    dir: &std::path::Path,
    credentials: &tool_node::Credentials,
    author: &tool_node::Credentials,
) -> tool_node::ToolNode {
    open_list_through(dir, credentials, author, None).await
}

pub async fn open_list_through(
    dir: &std::path::Path,
    credentials: &tool_node::Credentials,
    author: &tool_node::Credentials,
    relays: Option<tool_node::Relays>,
) -> tool_node::ToolNode {
    let author = key_of(author);
    let tool = list_tool_of(author, "");
    let node = tool_node::testing::open_node_of_installed_tool(
        tool,
        credentials,
        blobs_in(dir).await,
        relays,
        dir,
    )
    .await;
    if node.author() == author && node.versions().list_versions().unwrap().is_empty() {
        node.versions().publish_first_version().await.unwrap();
    }
    node
}

pub fn key_of(credentials: &tool_node::Credentials) -> tool::Author {
    tool_node::author(&credentials.verifying_key())
}

static OPEN: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, tool_node::Blobs>>,
> = std::sync::LazyLock::new(Default::default);

/// Opened once per device: a store is only open in one place at a time.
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

pub async fn until_writable(node: &tool_node::ToolNode) {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        while !node.versions().can_write().unwrap() {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the tool's version arrived in time")
}

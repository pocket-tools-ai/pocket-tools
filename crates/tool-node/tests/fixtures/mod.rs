// Each test file uses a different part of these.
#![allow(dead_code)]

use std::{collections::BTreeMap, sync::Arc};

use serde_json::json;
use tool::{Tool, ToolBundle};
use tool_node::ToolStore;

/// Who owns the tools of these fixtures, when nobody in particular does.
pub const AUTHOR: &str = "00000000000000000000000000000000000000000000000000000000000000aa";
/// The hash of the version `released` publishes.
pub const VERSION: &str = "version-1";

/// The hash of the shopping list's rules, which its fixture operations are
/// written under.
pub fn list_rules() -> String {
    static RULES: std::sync::LazyLock<String> =
        std::sync::LazyLock::new(|| list_tool("").rules_hash().to_string());
    RULES.clone()
}

fn authored_by(author: &str, files: BTreeMap<String, Vec<u8>>) -> Tool {
    ToolBundle::new(files)
        .unwrap()
        .made_by(author, &"00".repeat(16))
        .compile()
        .unwrap()
}

/// The author's version operation that pins `tool`'s rules, as it arrives.
pub fn version_op(tool: &Tool, hash: &str, seq: u64, deps: &[&str]) -> tool_node::Op {
    tool_node::Op {
        hash: hash.to_string(),
        author: tool.genesis().unwrap().author.clone(),
        timestamp: seq,
        op_type: "version".to_string(),
        payload: json!({ "bundle": tool.bundle().hash(), "rules": tool.rules_hash() }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        blobs: vec![tool::BlobHash::from(*tool.bundle().hash().as_bytes())],
        rules: String::new(),
    }
}

/// Publishes the version these fixtures' operations are written under, as
/// the author's device does when the tool is created.
pub fn released(store: ToolStore) -> ToolStore {
    let versions = store.versions_topic_id();
    let version = version_op(store.tool(), VERSION, 0, &[]);
    store.receive(&versions, 0, &version).unwrap();
    store
}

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
    let author = author.verifying_key().to_hex();
    let tool = list_tool_of(&author, "");
    let rules = tool.rules_hash();
    let blobs = blobs_in(dir).await;
    // As on a device that has the tool installed.
    let (bundle, _kept) = blobs.put_bundle(tool.bundle()).await.unwrap();
    blobs.keep_running(tool.network_id(), bundle).await.unwrap();
    let node = tool_node::ToolNode::open(tool, credentials.clone(), blobs, relays, None, dir)
        .await
        .unwrap();
    if node.author() == author && node.store().versions.published().unwrap().is_empty() {
        node.publish_version(bundle, rules, None).await.unwrap();
    }
    node
}

/// The device's blobs, in `dir`: opened once, as the app does, since a store
/// is only open in one place at a time.
pub async fn blobs_in(dir: &std::path::Path) -> tool_node::Blobs {
    static OPEN: std::sync::LazyLock<
        std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, tool_node::Blobs>>,
    > = std::sync::LazyLock::new(Default::default);
    if let Some(open) = OPEN.lock().unwrap().get(dir) {
        return open.clone();
    }
    let blobs = tool_node::Blobs::open(&dir.join("blobs")).await.unwrap();
    OPEN.lock()
        .unwrap()
        .insert(dir.to_path_buf(), blobs.clone());
    blobs
}

/// Waits until the author's version has reached the device, so it can write.
pub async fn until_writable(node: &tool_node::ToolNode) {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        while !node.store().versions.can_write().unwrap() {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the tool's version arrived in time")
}

const VALIDATE_REMOVE: &str = "export function validate(op, ctx) {
    return ctx.get(op.payload.item).type === 'add-item';
}";

/// A shopping list, with private lists too; `style` only changes how it looks.
pub fn list_tool(style: &str) -> Arc<Tool> {
    list_tool_of(AUTHOR, style)
}

/// The same list, made by `author`.
pub fn list_tool_of(author: &str, style: &str) -> Arc<Tool> {
    let files = [
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("style.css", style),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
        (
            "topics/items/ops/remove-item/schema.json",
            r#"{ "type": "object", "required": ["item"] }"#,
        ),
        ("topics/items/ops/remove-item/validate.js", VALIDATE_REMOVE),
        (
            "topics/items/ephemeral/typing/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        ("topics/secrets/topic.json", r#"{ "private": true }"#),
        (
            "topics/secrets/ephemeral/typing/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        (
            "topics/secrets/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string" } } }"#,
        ),
        (
            "topics/secrets/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
    ];
    let files: BTreeMap<String, Vec<u8>> = files
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    Arc::new(authored_by(author, files))
}

/// What `author` published at `seq` in their log, as it arrives from them.
pub fn published(
    author: &str,
    seq: u64,
    op_type: &str,
    payload: serde_json::Value,
    deps: &[&str],
) -> tool_node::Op {
    tool_node::Op {
        hash: format!("{author}-{seq}"),
        author: author.to_string(),
        timestamp: seq,
        op_type: op_type.to_string(),
        payload,
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        blobs: Vec::new(),
        rules: list_rules(),
    }
}

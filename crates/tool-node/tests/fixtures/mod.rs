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
        author: tool.origin().unwrap().author.clone(),
        timestamp: seq,
        op_type: "version".to_string(),
        payload: json!({ "bundle": tool.bundle().hash().unwrap(), "rules": tool.rules_hash() }),
        deps: deps.iter().map(|dep| dep.to_string()).collect(),
        rules: String::new(),
    }
}

/// Publishes the version these fixtures' operations are written under, as
/// the author's device does when the tool is created.
pub fn released(store: ToolStore) -> ToolStore {
    let versions = store.versions_topic().unwrap();
    let version = version_op(store.tool(), VERSION, 0, &[]);
    store.receive(&versions.id, 0, &version).unwrap();
    store
}

pub fn word_list(private: bool, extra_files: &[(&str, &str)]) -> Tool {
    let topic_config = format!(r#"{{ "private": {private} }}"#);
    let base = [
        ("manifest.json", r#"{ "name": "Paraules", "icon": "icon.svg" }"#),
        ("icon.svg", "<svg/>"),
        ("topics/words/topic.json", topic_config.as_str()),
        (
            "topics/words/ops/add-word/schema.json",
            r#"{ "type": "object", "required": ["word"], "properties": { "word": { "type": "string" } }, "additionalProperties": false }"#,
        ),
        (
            "topics/words/ops/add-word/validate.js",
            "export function validate(op) { return op.payload.word.trim().length > 0; }",
        ),
        (
            "topics/words/ops/add-word/notify.js",
            "export function notify(op, ctx) {
                if (op.author === ctx.me) return null;
                if (op.payload.word === 'trencat') return { heading: 'no body or title' };
                return {
                    title: 'Paraules',
                    body: op.payload.word,
                    largeIcon: { letterTile: { text: 'P', backgroundColor: '#fff', textColor: '#000' } },
                };
            }",
        ),
        ("topics/words/ops/mark-learned/schema.json", r#"{ "type": "object", "required": ["word"] }"#),
        (
            "topics/words/ops/mark-learned/validate.js",
            "export function validate(op, ctx) { return ctx.get(op.payload.word).type === 'add-word'; }",
        ),
    ];
    let files: BTreeMap<String, Vec<u8>> = base
        .iter()
        .chain(extra_files)
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    authored_by(AUTHOR, files)
}

/// An operation written under `tool`'s rules.
pub fn op(tool: &Tool, op_type: &str, payload: serde_json::Value) -> tool_node::Op {
    tool_node::Op {
        hash: "op-hash".to_string(),
        author: "marta".to_string(),
        timestamp: 1,
        op_type: op_type.to_string(),
        payload,
        deps: Vec::new(),
        rules: tool.rules_hash().to_string(),
    }
}

/// Opens the shopping list `author` made on the device with these
/// credentials. The author's own device publishes the list's first version,
/// as it does when a tool is created.
pub async fn open_list(
    dir: &std::path::Path,
    credentials: &tool_node::Credentials,
    author: &tool_node::Credentials,
) -> tool_node::ToolNode {
    let author = author.verifying_key().to_hex();
    let tool = list_tool_of(&author, "");
    let rules = tool.rules_hash().to_string();
    let bundle = tool.bundle().hash().unwrap();
    let node = tool_node::ToolNode::open(tool, credentials.clone(), bundles(), dir)
        .await
        .unwrap();
    if node.author() == author && node.store().versions().unwrap().is_empty() {
        node.publish_version(&bundle, &rules).await.unwrap();
    }
    node
}

/// Waits until the author's version has reached the device, so it can write.
pub async fn until_writable(node: &tool_node::ToolNode) {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        while !node.store().can_write().unwrap() {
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
        rules: list_rules(),
    }
}

/// Zips kept in memory, shared by every device of a test as a mailbox would.
#[derive(Default)]
pub struct MemoryBundles(std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>);

#[async_trait::async_trait]
impl tool_node::Bundles for MemoryBundles {
    async fn keep(&self, zip: &[u8]) -> Result<String, String> {
        let hash = blake3::hash(zip).to_hex().to_string();
        self.0.lock().unwrap().insert(hash.clone(), zip.to_vec());
        Ok(hash)
    }

    async fn share(&self, zip: Vec<u8>) -> Result<(), String> {
        self.keep(&zip).await.map(|_| ())
    }

    async fn fetch(&self, hash: &str) -> Result<Vec<u8>, String> {
        let kept = self.0.lock().unwrap().get(hash).cloned();
        kept.ok_or_else(|| format!("nobody has the zip {hash}"))
    }
}

/// The zips every fixture device shares.
pub fn bundles() -> Arc<dyn tool_node::Bundles> {
    static BUNDLES: std::sync::LazyLock<Arc<MemoryBundles>> =
        std::sync::LazyLock::new(|| Arc::new(MemoryBundles::default()));
    BUNDLES.clone()
}

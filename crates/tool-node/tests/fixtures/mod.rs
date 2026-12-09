// Each test file uses a different part of these.
#![allow(dead_code)]

use std::{collections::BTreeMap, sync::Arc};

use tool::{Tool, ToolBundle};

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
    ToolBundle::new(files).unwrap().compile().unwrap()
}

pub fn op(op_type: &str, payload: serde_json::Value) -> tool_node::Op {
    tool_node::Op {
        hash: "op-hash".to_string(),
        author: "marta".to_string(),
        timestamp: 1,
        op_type: op_type.to_string(),
        payload,
        deps: Vec::new(),
        origin: None,
    }
}

const VALIDATE_REMOVE: &str = "export function validate(op, ctx) {
    return ctx.get(op.payload.item).type === 'add-item';
}";

/// A shopping list, with private lists too; `style` only changes how it looks.
pub fn list_tool(style: &str) -> Arc<Tool> {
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
    Arc::new(ToolBundle::new(files).unwrap().compile().unwrap())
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
        origin: None,
    }
}

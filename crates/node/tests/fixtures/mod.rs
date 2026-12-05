// Each test file uses a different part of these.
#![allow(dead_code)]

use std::collections::BTreeMap;

use tool::Tool;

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
    Tool::from_files(files).unwrap()
}

pub fn op(op_type: &str, payload: serde_json::Value) -> node::Op {
    node::Op {
        hash: "op-hash".to_string(),
        author: "marta".to_string(),
        timestamp: 1,
        op_type: op_type.to_string(),
        payload,
        deps: Vec::new(),
    }
}

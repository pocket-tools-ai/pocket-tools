use std::collections::BTreeMap;

use tool::{Tool, ToolBundle};
use tool_fuzzer::{Findings, Kind};

/// A shared list where `check-item` and `remove-item` refer to an `add-item`.
fn list_tool() -> BTreeMap<&'static str, String> {
    let item = r#"{ "type": "object", "required": ["item"], "additionalProperties": false,
        "properties": { "item": { "type": "string", "minLength": 1, "maxLength": 128 } } }"#;
    BTreeMap::from([
        ("view/ui/manifest.json", r#"{ "name": "Compra", "icon": "icon.svg" }"#.to_string()),
        ("view/ui/icon.svg", "<svg/>".to_string()),
        ("view/ui/index.html", "<h1>Compra</h1>".to_string()),
        ("view/AGENTS.md", "# An eina de butxaca".to_string()),
        ("rules/topics/items/topic.json", r#"{ "private": false }"#.to_string()),
        (
            "rules/topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "additionalProperties": false,
                "properties": { "text": { "type": "string", "minLength": 1, "maxLength": 200 } } }"#
                .to_string(),
        ),
        (
            "rules/topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }".to_string(),
        ),
        ("rules/topics/items/ops/check-item/schema.json", item.to_string()),
        (
            "rules/topics/items/ops/check-item/validate.js",
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item.type === 'add-item'; }".to_string(),
        ),
        ("rules/topics/items/ops/remove-item/schema.json", item.to_string()),
        (
            "rules/topics/items/ops/remove-item/validate.js",
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item.type === 'add-item' && item.author === op.author; }".to_string(),
        ),
    ])
}

fn tool_of(files: &BTreeMap<&'static str, String>) -> Tool {
    ToolBundle::new(
        files
            .iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect(),
    )
    .unwrap()
    .made_by_stand_in("the author")
    .compile()
    .unwrap()
}

fn fuzz(files: &BTreeMap<&'static str, String>) -> Findings {
    tool_fuzzer::run(&tool_of(files), 1)
}

fn with(path: &'static str, contents: &str) -> BTreeMap<&'static str, String> {
    let mut files = list_tool();
    files.insert(path, contents.to_string());
    files
}

fn has(list: &[tool_fuzzer::Finding], kind: Kind) -> bool {
    list.iter()
        .any(|finding| serde_json::to_value(kind).unwrap() == finding.kind)
}

#[test]
fn a_sound_tool_has_nothing_to_report() {
    let findings = fuzz(&list_tool());
    assert_eq!(findings.problems, Vec::new());
    assert_eq!(findings.notes, Vec::new());
}

#[test]
fn accepting_a_reference_to_any_type_is_noted() {
    // Looks the item up, then forgets to check what it is.
    let findings = fuzz(&with(
        "rules/topics/items/ops/check-item/validate.js",
        "export function validate(op, ctx) { ctx.get(op.payload.item); return true; }",
    ));
    // Found by watching ctx.get: the schema says nothing about references.
    assert!(has(&findings.notes, Kind::AcceptsSeveralTypes));
    assert_eq!(findings.problems, Vec::new());
}

#[test]
fn an_endless_loop_is_a_problem() {
    let findings = fuzz(&with(
        "rules/topics/items/ops/add-item/validate.js",
        "export function validate(op) { if (op.payload.text.includes('a')) { while (true) {} } return true; }",
    ));
    assert!(has(&findings.problems, Kind::RanOutOfSteps));
}

#[test]
fn a_rule_that_needs_the_clock_never_accepts() {
    let findings = fuzz(&with(
        "rules/topics/items/ops/add-item/validate.js",
        "export function validate(op) { return Date.now() > 0; }",
    ));
    assert!(has(&findings.notes, Kind::NeverAccepted));
}

#[test]
fn a_schema_allowing_huge_payloads_is_not_made_up_from() {
    for schema in [
        r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string", "minLength": 4000000000 } } }"#,
        r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string", "maxLength": 1000000000000 } } }"#,
        r#"{ "type": "array", "minItems": 100, "items": { "type": "array", "minItems": 100, "items": { "type": "array", "minItems": 100 } } }"#,
        r##"{ "type": "array", "items": { "$ref": "#" } }"##,
    ] {
        let findings = fuzz(&with("rules/topics/items/ops/add-item/schema.json", schema));
        assert!(has(&findings.notes, Kind::NoPayloadFits), "{schema}");
    }
}

#[test]
fn a_schema_that_requires_itself_ends() {
    let findings = fuzz(&with(
        "rules/topics/items/ops/add-item/schema.json",
        r##"{ "type": "object", "required": ["next"], "properties": { "next": { "$ref": "#" } } }"##,
    ));
    assert!(has(&findings.notes, Kind::NoPayloadFits));
}

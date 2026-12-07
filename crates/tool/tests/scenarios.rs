use std::collections::BTreeMap;

use tool::{ProblemKind, Tool, ToolBundle, ToolError};

/// A shared list where `check-item` and `remove-item` refer to an `add-item`.
fn list_tool() -> BTreeMap<&'static str, String> {
    let item = r#"{ "type": "object", "required": ["item"], "additionalProperties": false,
        "properties": { "item": { "type": "string", "minLength": 1, "maxLength": 128 } } }"#;
    BTreeMap::from([
        ("manifest.json", r#"{ "name": "Compra", "icon": "icon.svg" }"#.to_string()),
        ("icon.svg", "<svg/>".to_string()),
        ("index.html", "<h1>Compra</h1>".to_string()),
        ("README.md", "# An eina de butxaca".to_string()),
        ("topics/items/topic.json", r#"{ "private": false }"#.to_string()),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "additionalProperties": false,
                "properties": { "text": { "type": "string", "minLength": 1, "maxLength": 200 } } }"#
                .to_string(),
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }".to_string(),
        ),
        ("topics/items/ops/check-item/schema.json", item.to_string()),
        (
            "topics/items/ops/check-item/validate.js",
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }".to_string(),
        ),
        ("topics/items/ops/remove-item/schema.json", item.to_string()),
        (
            "topics/items/ops/remove-item/validate.js",
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item' && item.author === op.author; }".to_string(),
        ),
    ])
}

fn read(files: &BTreeMap<&'static str, String>) -> Result<Tool, ToolError> {
    ToolBundle::new(
        files
            .iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect(),
    )
    .unwrap()
    .compile()
}

fn with(path: &'static str, contents: &str) -> BTreeMap<&'static str, String> {
    let mut files = list_tool();
    files.insert(path, contents.to_string());
    files
}

const SCENARIOS: &str = r#"{ "items": [
    { "name": "pomes", "author": "marta", "type": "add-item", "payload": { "text": "pomes" } },
    { "author": "joan", "type": "remove-item", "payload": { "item": "pomes" }, "refused": true },
    { "author": "marta", "type": "remove-item", "payload": { "item": "pomes" } }
] }"#;

#[test]
fn a_tool_whose_scenarios_hold_is_read() {
    assert!(read(&with("scenarios.json", SCENARIOS)).is_ok());
}

#[test]
fn a_tool_whose_rules_do_other_than_its_scenarios_say_is_not_read() {
    let mut anyone_removes = with("scenarios.json", SCENARIOS);
    anyone_removes.insert(
        "topics/items/ops/remove-item/validate.js",
        "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }".to_string(),
    );
    let Err(ToolError::Rules(problems)) = read(&anyone_removes) else {
        panic!("rules that break their scenarios were read");
    };
    assert_eq!(problems[0].file, "scenarios.json");
    assert!(
        matches!(&problems[0].kind, ProblemKind::ScenarioAccepted(message)
            if message.contains("step 2 (remove-item by joan) should be refused")),
        "{problems:?}"
    );
}

#[test]
fn scenarios_that_are_not_steps_are_a_problem() {
    let Err(ToolError::Rules(problems)) = read(&with("scenarios.json", "[]")) else {
        panic!("scenarios that are not steps were read");
    };
    assert!(matches!(problems[0].kind, ProblemKind::InvalidScenarios(_)));
}

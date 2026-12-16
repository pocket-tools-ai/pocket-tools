use std::collections::BTreeMap;

use tool::{Problem, ProblemKind, Tool, ToolBundle, ToolError};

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
    .made_by_stand_in("the author")
    .compile()
}

fn scenario_problems(files: &BTreeMap<&'static str, String>) -> Vec<Problem> {
    read(files).unwrap().check_scenarios()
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
fn a_tool_whose_scenarios_hold_passes() {
    assert_eq!(scenario_problems(&with("scenarios.json", SCENARIOS)), []);
}

#[test]
fn rules_that_do_other_than_the_scenarios_say_are_a_problem() {
    let mut anyone_removes = with("scenarios.json", SCENARIOS);
    anyone_removes.insert(
        "topics/items/ops/remove-item/validate.js",
        "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }".to_string(),
    );
    let problems = scenario_problems(&anyone_removes);
    assert_eq!(problems[0].file, "scenarios.json");
    assert!(
        matches!(&problems[0].kind, ProblemKind::ScenarioAccepted(message)
            if message.contains("step 2 (remove-item by joan) should be refused")),
        "{problems:?}"
    );
}

#[test]
fn scenarios_that_are_not_steps_are_a_problem() {
    let problems = scenario_problems(&with("scenarios.json", "[]"));
    assert!(matches!(problems[0].kind, ProblemKind::InvalidScenarios(_)));
}

#[test]
fn rules_see_hashes_and_keys_where_the_scenarios_say_names() {
    let mut as_in_the_app = with("scenarios.json", SCENARIOS);
    as_in_the_app.insert(
        "topics/items/ops/add-item/validate.js",
        "export function validate(op) { const hex = /^[0-9a-f]{64}$/; return hex.test(op.hash) && hex.test(op.author) && op.payload.text === 'pomes'; }".to_string(),
    );
    as_in_the_app.insert(
        "topics/items/ops/remove-item/validate.js",
        "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.hash === op.payload.item && item.author === op.author; }".to_string(),
    );
    assert_eq!(scenario_problems(&as_in_the_app), []);
}

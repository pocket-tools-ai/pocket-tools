use std::collections::BTreeMap;

use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tool::ToolBundle;
use tool_repository::{Report, check_zip};

/// A shared list where `check-item` and `remove-item` refer to an `add-item`.
fn list_tool() -> BTreeMap<&'static str, String> {
    let item = r#"{ "type": "object", "required": ["item"], "additionalProperties": false,
        "properties": { "item": { "type": "string", "minLength": 1, "maxLength": 128, "refersTo": "add-item" } } }"#;
    BTreeMap::from([
        ("manifest.json", r#"{ "name": "Compra", "icon": "icon.svg" }"#.to_string()),
        ("icon.svg", "<svg/>".to_string()),
        ("index.html", "<h1>Compra</h1>".to_string()),
        ("README.md", "# An eina de butxaca".to_string()),
        ("topics/items/topic.json", r#"{ "private": false }"#.to_string()),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "examples": [{ "text": "pomes" }], "additionalProperties": false,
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

fn check(files: &BTreeMap<&'static str, String>) -> Report {
    let bundle = ToolBundle::new(
        files
            .iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect(),
    )
    .unwrap();
    let zip = bundle.to_zip().unwrap();
    check_zip(
        &zip,
        16 * 1024 * 1024,
        &JsonSchemaValidator::default(),
        &QuickJsSandbox::default(),
        1,
    )
    .1
}

fn with(path: &'static str, contents: &str) -> BTreeMap<&'static str, String> {
    let mut files = list_tool();
    files.insert(path, contents.to_string());
    files
}

fn mentions(list: &[String], text: &str) -> bool {
    list.iter().any(|item| item.contains(text))
}

#[test]
fn a_sound_tool_passes_with_nothing_to_note() {
    let report = check(&list_tool());
    assert_eq!(report.problems, Vec::<String>::new());
    assert_eq!(report.notes, Vec::<String>::new());
    assert!(report.valid);
}

#[test]
fn accepting_a_reference_to_nothing_is_a_problem() {
    let report = check(&with(
        "topics/items/ops/check-item/validate.js",
        "export function validate() { return true; }",
    ));
    assert!(!report.valid);
    assert!(
        mentions(
            &report.problems,
            "refers to an operation that does not exist"
        ),
        "{report:?}"
    );
    assert!(
        mentions(&report.problems, "refers to an operation of type"),
        "{report:?}"
    );
}

#[test]
fn an_endless_loop_is_a_problem() {
    let report = check(&with(
        "topics/items/ops/add-item/validate.js",
        "export function validate(op) { if (op.payload.text.includes('a')) { while (true) {} } return true; }",
    ));
    assert!(mentions(&report.problems, "ran out of steps"), "{report:?}");
}

#[test]
fn a_rule_that_needs_the_clock_never_accepts() {
    let report = check(&with(
        "topics/items/ops/add-item/validate.js",
        "export function validate(op) { return Date.now() > 0; }",
    ));
    assert!(mentions(&report.notes, "refused all"), "{report:?}");
}

#[test]
fn refers_to_must_name_an_operation_type_of_the_topic() {
    let report = check(&with(
        "topics/items/ops/check-item/schema.json",
        r#"{ "type": "object", "required": ["item"], "properties": { "item": { "type": "string", "refersTo": "add-iteem" } } }"#,
    ));
    assert!(
        mentions(&report.problems, "refers to add-iteem"),
        "{report:?}"
    );
}

#[test]
fn checks_json_says_what_the_rules_are_meant_to_do() {
    let checks = r#"{ "items": [
        { "name": "pomes", "author": "marta", "type": "add-item", "payload": { "text": "pomes" } },
        { "author": "joan", "type": "remove-item", "payload": { "item": "pomes" }, "refused": true },
        { "author": "marta", "type": "remove-item", "payload": { "item": "pomes" } }
    ] }"#;
    assert!(check(&with("checks.json", checks)).valid);

    let mut anyone_removes = with("checks.json", checks);
    anyone_removes.insert(
        "topics/items/ops/remove-item/validate.js",
        "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }".to_string(),
    );
    let report = check(&anyone_removes);
    assert!(
        mentions(
            &report.problems,
            "step 2 (remove-item by joan) should be refused"
        ),
        "{report:?}"
    );
}

#[test]
fn a_missing_readme_is_noted() {
    let mut files = list_tool();
    files.remove("README.md");
    let report = check(&files);
    assert!(report.valid);
    assert!(
        mentions(&report.notes, "README.md is missing"),
        "{report:?}"
    );
}

#[test]
fn an_example_that_does_not_fit_its_schema_is_a_problem() {
    let report = check(&with(
        "topics/items/ops/add-item/schema.json",
        r#"{ "type": "object", "required": ["text"], "examples": [{ "text": 3 }], "properties": { "text": { "type": "string" } } }"#,
    ));
    assert!(
        mentions(&report.problems, "example 1 does not match"),
        "{report:?}"
    );
}

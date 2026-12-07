use std::collections::BTreeMap;

use tool::ToolBundle;
use tool_checks::{Finding, FindingKind, Report, check};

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

fn check_files(files: &BTreeMap<&'static str, String>) -> Report {
    let bundle = ToolBundle::new(
        files
            .iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect(),
    )
    .unwrap();
    check(&bundle, 1)
}

fn with(path: &'static str, contents: &str) -> BTreeMap<&'static str, String> {
    let mut files = list_tool();
    files.insert(path, contents.to_string());
    files
}

fn mentions(list: &[Finding], text: &str) -> bool {
    list.iter().any(|finding| finding.message.contains(text))
}

fn has(list: &[Finding], kind: FindingKind) -> bool {
    list.iter().any(|finding| finding.kind == kind)
}

#[test]
fn a_sound_tool_passes_with_nothing_to_note() {
    let report = check_files(&list_tool());
    assert_eq!(report.problems, Vec::new());
    assert_eq!(report.notes, Vec::new());
    assert!(report.valid);
}

#[test]
fn accepting_a_reference_to_nothing_is_a_problem() {
    // Looks the item up, then forgets to refuse when there is none.
    let report = check_files(&with(
        "topics/items/ops/check-item/validate.js",
        "export function validate(op, ctx) { ctx.get(op.payload.item); return true; }",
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
        has(&report.problems, FindingKind::AcceptsMissingReference),
        "{report:?}"
    );
    // Found by watching ctx.get: the schema says nothing about references.
    assert!(
        has(&report.notes, FindingKind::AcceptsSeveralTypes),
        "{report:?}"
    );
}

#[test]
fn an_endless_loop_is_a_problem() {
    let report = check_files(&with(
        "topics/items/ops/add-item/validate.js",
        "export function validate(op) { if (op.payload.text.includes('a')) { while (true) {} } return true; }",
    ));
    assert!(mentions(&report.problems, "ran out of steps"), "{report:?}");
}

#[test]
fn a_rule_that_needs_the_clock_never_accepts() {
    let report = check_files(&with(
        "topics/items/ops/add-item/validate.js",
        "export function validate(op) { return Date.now() > 0; }",
    ));
    assert!(mentions(&report.notes, "refused all"), "{report:?}");
}

#[test]
fn checks_json_says_what_the_rules_are_meant_to_do() {
    let checks = r#"{ "items": [
        { "name": "pomes", "author": "marta", "type": "add-item", "payload": { "text": "pomes" } },
        { "author": "joan", "type": "remove-item", "payload": { "item": "pomes" }, "refused": true },
        { "author": "marta", "type": "remove-item", "payload": { "item": "pomes" } }
    ] }"#;
    assert!(check_files(&with("checks.json", checks)).valid);

    let mut anyone_removes = with("checks.json", checks);
    anyone_removes.insert(
        "topics/items/ops/remove-item/validate.js",
        "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }".to_string(),
    );
    let report = check_files(&anyone_removes);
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
    let report = check_files(&files);
    assert!(report.valid);
    assert!(
        mentions(&report.notes, "README.md is missing"),
        "{report:?}"
    );
}

#[test]
fn a_schema_asking_for_huge_lengths_is_not_made_up_from() {
    let report = check_files(&with(
        "topics/items/ops/add-item/schema.json",
        r#"{ "type": "object", "required": ["text"], "properties": { "text": { "type": "string", "minLength": 4000000000 } } }"#,
    ));
    assert!(has(&report.notes, FindingKind::NoPayloadFits), "{report:?}");
}

#[test]
fn a_schema_that_requires_itself_ends() {
    let report = check_files(&with(
        "topics/items/ops/add-item/schema.json",
        r##"{ "type": "object", "required": ["next"], "properties": { "next": { "$ref": "#" } } }"##,
    ));
    assert!(has(&report.notes, FindingKind::NoPayloadFits), "{report:?}");
}

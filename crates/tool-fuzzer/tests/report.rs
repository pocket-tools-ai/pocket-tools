//! The one report an agent reads: what stops a tool from being installed,
//! and what made-up operations show about its rules.

use std::collections::BTreeMap;

use tool::ToolBundle;
use tool_fuzzer::report::{Report, check};

const REFUSES_NOTHING: &str = "topics/items/ops/check-item/validate.js";

/// A shared list where `check-item` refers to an `add-item`. `check_item` is
/// the rule that says so.
fn report_on(check_item: &str) -> Report {
    let files = BTreeMap::from([
        (
            "manifest.json",
            r#"{ "name": "Compra", "icon": "icon.svg" }"#,
        ),
        ("icon.svg", "<svg/>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"], "additionalProperties": false,
                "properties": { "text": { "type": "string", "minLength": 1, "maxLength": 200 } } }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        ),
        (
            "topics/items/ops/check-item/schema.json",
            r#"{ "type": "object", "required": ["item"], "additionalProperties": false,
                "properties": { "item": { "type": "string", "minLength": 1, "maxLength": 128 } } }"#,
        ),
        (REFUSES_NOTHING, check_item),
    ]);
    let files = files
        .into_iter()
        .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
        .collect();
    check(ToolBundle::new(files).unwrap(), 1)
}

fn kinds(findings: &[tool_fuzzer::report::Finding]) -> Vec<&str> {
    findings
        .iter()
        .map(|finding| finding.kind.as_str())
        .collect()
}

#[test]
fn a_sound_tool_passes() {
    let report = report_on(
        "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item !== null && item.type === 'add-item'; }",
    );

    assert_eq!(
        report,
        Report {
            valid: true,
            ..Report::default()
        }
    );
}

#[test]
fn rules_that_do_not_compile_are_a_problem() {
    let report = report_on("export function validate(op, ctx) { return ");

    assert!(!report.valid);
    assert_eq!(report.problems.len(), 1);
    assert_eq!(report.problems[0].at, REFUSES_NOTHING);
    assert!(report.notes.is_empty());
}

#[test]
fn what_made_up_operations_show_is_in_the_report() {
    // It compiles and no scenario says otherwise, but it looks the item up
    // and then forgets to refuse when there is none.
    let report =
        report_on("export function validate(op, ctx) { ctx.get(op.payload.item); return true; }");

    assert!(!report.valid);
    assert_eq!(kinds(&report.problems), ["accepts-missing-reference"]);
    assert_eq!(report.problems[0].at, "topics/items/ops/check-item");
    assert!(kinds(&report.notes).contains(&"accepts-several-types"));
}

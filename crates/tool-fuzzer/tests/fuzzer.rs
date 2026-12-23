use tool::testing::TestTool;
use tool_fuzzer::{Findings, Kind};

/// A shared list where `check-item` and `remove-item` refer to an `add-item`.
fn list_tool() -> TestTool {
    let item = r#"{ "type": "object", "required": ["item"], "additionalProperties": false,
        "properties": { "item": { "type": "string", "minLength": 1, "maxLength": 128 } } }"#;
    TestTool::new()
        .ui("index.html", "<h1>Compra</h1>")
        .file("AGENTS.md", "# An eina de butxaca")
        .public_topic("items")
        .op(
            "items",
            "add-item",
            r#"{ "type": "object", "required": ["text"], "additionalProperties": false,
                "properties": { "text": { "type": "string", "minLength": 1, "maxLength": 200 } } }"#,
            "export function validate(op) { return op.payload.text.trim().length > 0; }",
        )
        .op(
            "items",
            "check-item",
            item,
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item.type === 'add-item'; }",
        )
        .op(
            "items",
            "remove-item",
            item,
            "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item.type === 'add-item' && item.author === op.author; }",
        )
}

fn fuzz(tool: TestTool) -> Findings {
    tool_fuzzer::run(&tool.compile(), 1)
}

fn has(list: &[tool_fuzzer::Finding], kind: Kind) -> bool {
    list.iter()
        .any(|finding| serde_json::to_value(kind).unwrap() == finding.kind)
}

#[test]
fn a_sound_tool_has_nothing_to_report() {
    let findings = fuzz(list_tool());
    assert_eq!(findings.problems, Vec::new());
    assert_eq!(findings.notes, Vec::new());
}

#[test]
fn accepting_a_reference_to_any_type_is_noted() {
    // Looks the item up, then forgets to check what it is.
    let findings = fuzz(list_tool().validate(
        "items",
        "check-item",
        "export function validate(op, ctx) { ctx.get(op.payload.item); return true; }",
    ));
    // Found by watching ctx.get: the schema says nothing about references.
    assert!(has(&findings.notes, Kind::AcceptsSeveralTypes));
    assert_eq!(findings.problems, Vec::new());
}

#[test]
fn an_endless_loop_is_a_problem() {
    let findings = fuzz(list_tool().validate("items", "add-item", "export function validate(op) { if (op.payload.text.includes('a')) { while (true) {} } return true; }"));
    assert!(has(&findings.problems, Kind::RanOutOfSteps));
}

#[test]
fn a_rule_that_needs_the_clock_never_accepts() {
    let findings = fuzz(list_tool().validate(
        "items",
        "add-item",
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
        let findings = fuzz(list_tool().schema("items", "add-item", schema));
        assert!(has(&findings.notes, Kind::NoPayloadFits), "{schema}");
    }
}

#[test]
fn a_schema_that_requires_itself_ends() {
    let findings = fuzz(list_tool().schema("items", "add-item", r##"{ "type": "object", "required": ["next"], "properties": { "next": { "$ref": "#" } } }"##));
    assert!(has(&findings.notes, Kind::NoPayloadFits));
}

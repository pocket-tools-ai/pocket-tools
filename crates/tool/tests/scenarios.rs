use tool::{Problem, ProblemKind, testing::TestTool};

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

fn scenario_problems(tool: TestTool) -> Vec<Problem> {
    tool.compile().check_scenarios()
}

const SCENARIOS: &str = r#"{ "items": [
    { "name": "pomes", "author": "marta", "type": "add-item", "payload": { "text": "pomes" } },
    { "author": "joan", "type": "remove-item", "payload": { "item": { "$step": "pomes" } }, "refused": true },
    { "author": "marta", "type": "remove-item", "payload": { "item": { "$step": "pomes" } } }
] }"#;

#[test]
fn a_tool_whose_scenarios_hold_passes() {
    assert_eq!(scenario_problems(list_tool().scenarios(SCENARIOS)), []);
}

#[test]
fn rules_that_do_other_than_the_scenarios_say_are_a_problem() {
    let mut anyone_removes = list_tool().scenarios(SCENARIOS);
    anyone_removes = anyone_removes.validate("items", "remove-item", "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return item.type === 'add-item'; }");
    let problems = scenario_problems(anyone_removes);
    assert_eq!(problems[0].file, "scenarios.json");
    assert!(
        matches!(&problems[0].kind, ProblemKind::ScenarioAccepted(message)
            if message.contains("step 2 (remove-item by joan) should be refused")),
        "{problems:?}"
    );
}

#[test]
fn scenarios_that_are_not_steps_are_a_problem() {
    let problems = scenario_problems(list_tool().scenarios("[]"));
    assert!(matches!(problems[0].kind, ProblemKind::InvalidScenarios(_)));
}

#[test]
fn only_a_step_reference_names_a_step() {
    let mut text_check = list_tool().scenarios(r#"{ "items": [
            { "name": "pomes", "author": "marta", "type": "add-item", "payload": { "text": "pomes" } },
            { "author": "marta", "type": "add-item", "payload": { "text": "pomes" } },
            { "author": "joan", "type": "check-item", "payload": { "item": "pomes" }, "refused": true }
        ] }"#);
    text_check = text_check.validate(
        "items",
        "add-item",
        "export function validate(op) { return op.payload.text === 'pomes'; }",
    );
    assert_eq!(scenario_problems(text_check), []);

    let problems = scenario_problems(list_tool().scenarios(
        r#"{ "items": [
            { "author": "joan", "type": "check-item", "payload": { "item": { "$step": "peres" } } }
        ] }"#,
    ));
    assert!(
        matches!(&problems[0].kind, ProblemKind::InvalidScenarios(message)
            if message.contains("no earlier step is called peres")),
        "{problems:?}"
    );
}

#[test]
fn a_step_said_to_be_refused_that_waits_is_refused_to_what_names_it() {
    let nothing = "ab".repeat(32);
    let scenarios = format!(
        r#"{{ "items": [
            {{ "name": "waits", "author": "joan", "type": "check-item", "payload": {{ "item": "{nothing}" }}, "refused": true }},
            {{ "author": "marta", "type": "check-item", "payload": {{ "item": {{ "$step": "waits" }} }} }}
        ] }}"#
    );
    let problems = scenario_problems(list_tool().scenarios(&scenarios));
    assert!(
        matches!(&problems[..], [Problem { kind: ProblemKind::ScenarioRefused(message), .. }]
            if message.contains("step 2") && message.contains("refused")),
        "{problems:?}"
    );
}

#[test]
fn rules_see_hashes_and_keys_where_the_scenarios_say_names() {
    let mut as_in_the_app = list_tool().scenarios(SCENARIOS);
    as_in_the_app = as_in_the_app.validate("items", "add-item", "export function validate(op) { return /^[0-9a-f]{64}$/.test(op.author) && op.payload.text === 'pomes'; }");
    as_in_the_app = as_in_the_app.validate("items", "remove-item", "export function validate(op, ctx) { const item = ctx.get(op.payload.item); return /^[0-9a-f]{64}$/.test(op.payload.item) && item.author === op.author; }");
    assert_eq!(scenario_problems(as_in_the_app), []);
}

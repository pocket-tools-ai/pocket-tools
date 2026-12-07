mod fixtures;

use fixtures::{op, word_list};
use sandbox::{HostLookups, NoLookups, QuickJsSandbox, SandboxError};
use serde_json::{Value, json};
use tool::{RulesRejection as Rejection, Tool};
use tool_node::Op;

fn check(
    tool: &Tool,
    sandbox: &dyn sandbox::Sandbox,
    topic_type: &str,
    op: &Op,
    past: &dyn HostLookups,
) -> Result<(), Rejection> {
    tool.validate_rules(topic_type, op.for_rules(), sandbox, past)
}

struct PastWithOneWord;

impl HostLookups for PastWithOneWord {
    fn get(&self, hash: &str) -> Option<Value> {
        (hash == "word-hash").then(|| json!(op("add-word", json!({ "word": "poma" }))))
    }

    fn get_log(&self, _hash: &str, _max_ops: usize) -> Vec<Value> {
        Vec::new()
    }
}

#[test]
fn validate_must_return_true() {
    let tool = word_list(false, &[]);
    let sandbox = QuickJsSandbox::default();
    assert_eq!(
        check(
            &tool,
            &sandbox,
            "words",
            &op("add-word", json!({ "word": "poma" })),
            &NoLookups
        ),
        Ok(())
    );
    assert_eq!(
        check(
            &tool,
            &sandbox,
            "words",
            &op("add-word", json!({ "word": "  " })),
            &NoLookups
        ),
        Err(Rejection::NotTrue(serde_json::Value::Bool(false)))
    );
}

#[test]
fn validate_sees_the_causal_past_and_nothing_else() {
    let tool = word_list(false, &[]);
    let sandbox = QuickJsSandbox::default();
    let known = op("mark-learned", json!({ "word": "word-hash" }));
    assert_eq!(
        check(&tool, &sandbox, "words", &known, &PastWithOneWord),
        Ok(())
    );

    let elsewhere = op("mark-learned", json!({ "word": "somewhere-else" }));
    assert!(matches!(
        check(&tool, &sandbox, "words", &elsewhere, &PastWithOneWord),
        Err(Rejection::Failed(SandboxError::Threw(_)))
    ));
}

#[test]
fn a_validate_that_never_ends_rejects_the_op() {
    let endless = [(
        "topics/words/ops/add-word/validate.js",
        "export function validate() { for (;;) {} }",
    )];
    let tool = word_list(false, &endless);
    assert_eq!(
        check(
            &tool,
            &QuickJsSandbox::default(),
            "words",
            &op("add-word", json!({ "word": "poma" })),
            &NoLookups
        ),
        Err(Rejection::Failed(SandboxError::OutOfSteps))
    );
}

#[test]
fn a_validate_that_is_not_javascript_rejects_the_op() {
    let broken = [(
        "topics/words/ops/add-word/validate.js",
        "export function validate( {",
    )];
    let tool = word_list(false, &broken);
    assert!(matches!(
        check(
            &tool,
            &QuickJsSandbox::default(),
            "words",
            &op("add-word", json!({ "word": "poma" })),
            &NoLookups
        ),
        Err(Rejection::Failed(SandboxError::InvalidSource(_)))
    ));
}

#[test]
fn group_ops_are_not_the_tools_to_judge() {
    let tool = word_list(true, &[]);
    assert_eq!(
        check(
            &tool,
            &QuickJsSandbox::default(),
            "words",
            &op("add-member", json!({})),
            &NoLookups
        ),
        Ok(())
    );
}

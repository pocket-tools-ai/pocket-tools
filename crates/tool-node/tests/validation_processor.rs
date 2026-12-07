mod fixtures;

use fixtures::{op, word_list};
use sandbox::{HostLookups, NoLookups, QuickJsSandbox, SandboxError};
use serde_json::{Value, json};
use tool::RulesRejection as Rejection;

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
        tool.validate_rules(
            "words",
            &op("add-word", json!({ "word": "poma" })),
            &sandbox,
            &NoLookups
        ),
        Ok(())
    );
    assert_eq!(
        tool.validate_rules(
            "words",
            &op("add-word", json!({ "word": "  " })),
            &sandbox,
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
        tool.validate_rules("words", &known, &sandbox, &PastWithOneWord),
        Ok(())
    );

    let elsewhere = op("mark-learned", json!({ "word": "somewhere-else" }));
    assert!(matches!(
        tool.validate_rules("words", &elsewhere, &sandbox, &PastWithOneWord),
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
        tool.validate_rules(
            "words",
            &op("add-word", json!({ "word": "poma" })),
            &QuickJsSandbox::default(),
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
        tool.validate_rules(
            "words",
            &op("add-word", json!({ "word": "poma" })),
            &QuickJsSandbox::default(),
            &NoLookups
        ),
        Err(Rejection::Failed(SandboxError::InvalidSource(_)))
    ));
}

#[test]
fn group_ops_are_not_the_tools_to_judge() {
    let tool = word_list(true, &[]);
    assert_eq!(
        tool.validate_rules(
            "words",
            &op("add-member", json!({})),
            &QuickJsSandbox::default(),
            &NoLookups
        ),
        Ok(())
    );
}

mod fixtures;

use fixtures::{op, word_list};
use serde_json::{Value, json};
use tool::RulesRejection as Rejection;
use tool::{NoContext, SandboxError, TopicContext};

struct PastWithOneWord;

impl TopicContext for PastWithOneWord {
    fn get(&self, hash: &str) -> Option<Value> {
        (hash == "word-hash").then(|| json!({ "type": "add-word", "payload": { "word": "poma" } }))
    }

    fn get_log(&self, _hash: &str, _max_ops: usize) -> Vec<Value> {
        Vec::new()
    }
}

#[test]
fn validate_must_return_true() {
    let tool = word_list(false, &[]);
    assert_eq!(
        tool.validate_rules(
            "words",
            &op(&tool, "add-word", json!({ "word": "poma" })),
            &NoContext
        ),
        Ok(())
    );
    assert_eq!(
        tool.validate_rules(
            "words",
            &op(&tool, "add-word", json!({ "word": "  " })),
            &NoContext
        ),
        Err(Rejection::NotTrue(serde_json::Value::Bool(false)))
    );
}

#[test]
fn validate_sees_the_causal_past_and_nothing_else() {
    let tool = word_list(false, &[]);
    let known = op(&tool, "mark-learned", json!({ "word": "word-hash" }));
    assert_eq!(
        tool.validate_rules("words", &known, &PastWithOneWord),
        Ok(())
    );

    let elsewhere = op(&tool, "mark-learned", json!({ "word": "somewhere-else" }));
    assert!(matches!(
        tool.validate_rules("words", &elsewhere, &PastWithOneWord),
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
            &op(&tool, "add-word", json!({ "word": "poma" })),
            &NoContext
        ),
        Err(Rejection::Failed(SandboxError::OutOfSteps))
    );
}

#[test]
fn group_ops_are_not_the_tools_to_judge() {
    let tool = word_list(true, &[]);
    assert_eq!(
        tool.validate_rules("words", &op(&tool, "add-member", json!({})), &NoContext),
        Ok(())
    );
}

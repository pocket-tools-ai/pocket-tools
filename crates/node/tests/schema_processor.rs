mod fixtures;

use fixtures::word_list;
use node::processors::schema::{Rejection, check};
use schema::{CachedJsonSchema, SchemaError};
use serde_json::json;
use tool::UnknownOpType;

#[test]
fn the_payload_must_fit_the_schema() {
    let tool = word_list(false, &[]);
    let engine = CachedJsonSchema::default();
    assert_eq!(
        check(
            &tool,
            &engine,
            "words",
            "add-word",
            &json!({ "word": "poma" })
        ),
        Ok(())
    );
    assert!(matches!(
        check(&tool, &engine, "words", "add-word", &json!({ "word": 3 })),
        Err(Rejection::Schema(SchemaError::Mismatch(_)))
    ));
    assert!(matches!(
        check(
            &tool,
            &engine,
            "words",
            "add-word",
            &json!({ "word": "poma", "extra": true })
        ),
        Err(Rejection::Schema(SchemaError::Mismatch(_)))
    ));
}

#[test]
fn unknown_topic_and_op_types_are_rejected() {
    let tool = word_list(false, &[]);
    let engine = CachedJsonSchema::default();
    assert_eq!(
        check(&tool, &engine, "songs", "add-word", &json!({})),
        Err(Rejection::UnknownOpType(UnknownOpType::TopicType(
            "songs".to_string()
        )))
    );
    assert!(matches!(
        check(&tool, &engine, "words", "delete-everything", &json!({})),
        Err(Rejection::UnknownOpType(UnknownOpType::OpType { .. }))
    ));
}

#[test]
fn group_ops_pass_in_private_topics_only() {
    let engine = CachedJsonSchema::default();
    let private = word_list(true, &[]);
    assert_eq!(
        check(
            &private,
            &engine,
            "words",
            "add-member",
            &json!({ "anything": 1 })
        ),
        Ok(())
    );

    let public = word_list(false, &[]);
    assert!(matches!(
        check(&public, &engine, "words", "add-member", &json!({})),
        Err(Rejection::UnknownOpType(_))
    ));
}

#[test]
fn a_broken_schema_rejects_every_payload() {
    let bad_schema = [(
        "topics/words/ops/add-word/schema.json",
        r#"{ "type": "no-such-type" }"#,
    )];
    let tool = word_list(false, &bad_schema);
    assert!(matches!(
        check(
            &tool,
            &CachedJsonSchema::default(),
            "words",
            "add-word",
            &json!({ "word": "poma" })
        ),
        Err(Rejection::Schema(SchemaError::InvalidSchema(_)))
    ));
}

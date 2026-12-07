mod fixtures;

use fixtures::word_list;
use schema::{JsonSchemaValidator, SchemaError};
use serde_json::json;
use tool::SchemaRejection as Rejection;
use tool::UnknownOpType;

#[test]
fn the_payload_must_fit_the_schema() {
    let tool = word_list(false, &[]);
    let validator = JsonSchemaValidator::default();
    assert_eq!(
        tool.validate_schema("words", "add-word", &json!({ "word": "poma" }), &validator),
        Ok(())
    );
    assert!(matches!(
        tool.validate_schema("words", "add-word", &json!({ "word": 3 }), &validator),
        Err(Rejection::Schema(SchemaError::Mismatch(_)))
    ));
    assert!(matches!(
        tool.validate_schema(
            "words",
            "add-word",
            &json!({ "word": "poma", "extra": true }),
            &validator
        ),
        Err(Rejection::Schema(SchemaError::Mismatch(_)))
    ));
}

#[test]
fn unknown_topic_and_op_types_are_rejected() {
    let tool = word_list(false, &[]);
    let validator = JsonSchemaValidator::default();
    assert_eq!(
        tool.validate_schema("songs", "add-word", &json!({}), &validator),
        Err(Rejection::UnknownOpType(UnknownOpType::TopicType(
            "songs".to_string()
        )))
    );
    assert!(matches!(
        tool.validate_schema("words", "delete-everything", &json!({}), &validator),
        Err(Rejection::UnknownOpType(UnknownOpType::OpType { .. }))
    ));
}

#[test]
fn group_ops_pass_in_private_topics_only() {
    let validator = JsonSchemaValidator::default();
    let private = word_list(true, &[]);
    assert_eq!(
        private.validate_schema("words", "add-member", &json!({ "anything": 1 }), &validator),
        Ok(())
    );

    let public = word_list(false, &[]);
    assert!(matches!(
        public.validate_schema("words", "add-member", &json!({}), &validator),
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
        tool.validate_schema(
            "words",
            "add-word",
            &json!({ "word": "poma" }),
            &JsonSchemaValidator::default()
        ),
        Err(Rejection::Schema(SchemaError::InvalidSchema(_)))
    ));
}

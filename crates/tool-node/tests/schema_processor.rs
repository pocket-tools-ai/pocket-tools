mod fixtures;

use fixtures::word_list;
use schema::SchemaValidator;
use schema::{JsonSchemaValidator, SchemaError};
use serde_json::Value;
use serde_json::json;
use tool::UnknownOpType;
use tool::{SchemaRejection as Rejection, Tool};

fn check(
    tool: &Tool,
    schema_validator: &dyn SchemaValidator,
    topic_type: &str,
    op_type: &str,
    payload: &Value,
) -> Result<(), Rejection> {
    tool.validate_schema(topic_type, op_type, payload, schema_validator)
}

#[test]
fn the_payload_must_fit_the_schema() {
    let tool = word_list(false, &[]);
    let validator = JsonSchemaValidator::default();
    assert_eq!(
        check(
            &tool,
            &validator,
            "words",
            "add-word",
            &json!({ "word": "poma" })
        ),
        Ok(())
    );
    assert!(matches!(
        check(
            &tool,
            &validator,
            "words",
            "add-word",
            &json!({ "word": 3 })
        ),
        Err(Rejection::Schema(SchemaError::Mismatch(_)))
    ));
    assert!(matches!(
        check(
            &tool,
            &validator,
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
    let validator = JsonSchemaValidator::default();
    assert_eq!(
        check(&tool, &validator, "songs", "add-word", &json!({})),
        Err(Rejection::UnknownOpType(UnknownOpType::TopicType(
            "songs".to_string()
        )))
    );
    assert!(matches!(
        check(&tool, &validator, "words", "delete-everything", &json!({})),
        Err(Rejection::UnknownOpType(UnknownOpType::OpType { .. }))
    ));
}

#[test]
fn group_ops_pass_in_private_topics_only() {
    let validator = JsonSchemaValidator::default();
    let private = word_list(true, &[]);
    assert_eq!(
        check(
            &private,
            &validator,
            "words",
            "add-member",
            &json!({ "anything": 1 })
        ),
        Ok(())
    );

    let public = word_list(false, &[]);
    assert!(matches!(
        check(&public, &validator, "words", "add-member", &json!({})),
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
            &JsonSchemaValidator::default(),
            "words",
            "add-word",
            &json!({ "word": "poma" })
        ),
        Err(Rejection::Schema(SchemaError::InvalidSchema(_)))
    ));
}

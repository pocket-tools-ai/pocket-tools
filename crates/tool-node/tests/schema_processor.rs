mod fixtures;

use fixtures::word_list;
use serde_json::json;
use tool::SchemaRejection as Rejection;
use tool::UnknownOpType;

#[test]
fn the_payload_must_fit_the_schema() {
    let tool = word_list(false, &[]);
    assert_eq!(
        tool.validate_schema(
            &tool.rules_hash().to_string(),
            "words",
            "add-word",
            &json!({ "word": "poma" })
        ),
        Ok(())
    );
    assert!(matches!(
        tool.validate_schema(
            &tool.rules_hash().to_string(),
            "words",
            "add-word",
            &json!({ "word": 3 })
        ),
        Err(Rejection::Schema(_))
    ));
    assert!(matches!(
        tool.validate_schema(
            &tool.rules_hash().to_string(),
            "words",
            "add-word",
            &json!({ "word": "poma", "extra": true })
        ),
        Err(Rejection::Schema(_))
    ));
}

#[test]
fn unknown_topic_and_op_types_are_rejected() {
    let tool = word_list(false, &[]);
    assert_eq!(
        tool.validate_schema(
            &tool.rules_hash().to_string(),
            "songs",
            "add-word",
            &json!({})
        ),
        Err(Rejection::UnknownOpType(UnknownOpType::TopicType(
            "songs".to_string()
        )))
    );
    assert!(matches!(
        tool.validate_schema(
            &tool.rules_hash().to_string(),
            "words",
            "delete-everything",
            &json!({})
        ),
        Err(Rejection::UnknownOpType(UnknownOpType::OpType { .. }))
    ));
}

#[test]
fn group_ops_pass_in_private_topics_only() {
    let private = word_list(true, &[]);
    assert_eq!(
        private.validate_schema(
            &private.rules_hash().to_string(),
            "words",
            "add-member",
            &json!({ "anything": 1 })
        ),
        Ok(())
    );

    let public = word_list(false, &[]);
    assert!(matches!(
        public.validate_schema(
            &public.rules_hash().to_string(),
            "words",
            "add-member",
            &json!({})
        ),
        Err(Rejection::UnknownOpType(_))
    ));
}

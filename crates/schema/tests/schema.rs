use schema::{JsonSchemaValidator, SchemaError, SchemaValidator};
use serde_json::json;

#[test]
fn an_instance_that_matches_passes() {
    let schema = json!({ "type": "object", "required": ["word"] });
    assert_eq!(
        JsonSchemaValidator::default().check(&schema, &json!({ "word": "poma" })),
        Ok(())
    );
}

#[test]
fn an_instance_that_does_not_match_is_a_mismatch() {
    let schema = json!({ "type": "object", "required": ["word"] });
    assert!(matches!(
        JsonSchemaValidator::default().check(&schema, &json!({})),
        Err(SchemaError::Mismatch(_))
    ));
}

#[test]
fn a_broken_schema_is_reported_as_such() {
    let schema = json!({ "type": "no-such-type" });
    assert!(matches!(
        JsonSchemaValidator::default().check(&schema, &json!({})),
        Err(SchemaError::InvalidSchema(_))
    ));
}

#[test]
fn checking_twice_gives_the_same_answer() {
    let schemas = JsonSchemaValidator::default();
    let schema = json!({ "type": "string" });
    for _ in 0..2 {
        assert_eq!(schemas.check(&schema, &json!("poma")), Ok(()));
        assert!(schemas.check(&schema, &json!(3)).is_err());
    }
}

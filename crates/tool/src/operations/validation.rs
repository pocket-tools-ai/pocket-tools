use serde_json::{Map, Value, json};

use crate::{
    GroupOp, InvalidReference, LookupError, MissingOp, OpType, OpTypeLookup, OperationLookup,
    SandboxError, SchemaMismatch, Tool, UnknownOpType, WrittenOp, sandbox::VALIDATE_LIMITS,
};

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum RulesRejection {
    #[error(transparent)]
    UnknownOpType(#[from] UnknownOpType),
    #[error(
        "{0} changes who is in a private topic, which only the app does: a tool can't write it"
    )]
    GroupOp(GroupOp),
    #[error("the payload does not fit the schema: {0}")]
    Schema(SchemaMismatch),
    #[error("validate returned {0} instead of true")]
    NotTrue(Value),
    #[error("validate {0}")]
    Failed(SandboxError),
    #[error(transparent)]
    InvalidReference(InvalidReference),
}

#[derive(Debug, PartialEq, Eq)]
#[must_use]
pub enum RulesVerdict {
    Accepted,
    Refused(RulesRejection),
    /// Nothing is decided until that operation arrives.
    NamesMissingOp(MissingOp),
}

impl RulesVerdict {
    pub fn is_accepted(&self) -> bool {
        *self == RulesVerdict::Accepted
    }

    pub fn is_refused(&self) -> bool {
        matches!(self, RulesVerdict::Refused(_))
    }
}

impl Tool {
    /// `context` must answer alike on every device, or two would disagree.
    pub fn validate(
        &self,
        topic_type: &str,
        op: &WrittenOp,
        context: &dyn OperationLookup,
    ) -> RulesVerdict {
        // Group changes come as p2panda's space events, never as operations: one
        // by such a name is a forgery.
        let validate = match self.op_type(&op.rules, topic_type, &op.op_type) {
            Ok(OpTypeLookup::DefinedByTool(OpType {
                schema, validate, ..
            })) => match schema.check(&op.payload) {
                Ok(()) => validate,
                Err(mismatch) => return RulesVerdict::Refused(RulesRejection::Schema(mismatch)),
            },
            Ok(OpTypeLookup::GroupManagement(group_op, _)) => {
                return RulesVerdict::Refused(RulesRejection::GroupOp(group_op));
            }
            Err(unknown) => return RulesVerdict::Refused(unknown.into()),
        };
        let returned = match validate.call(
            "validate",
            &json!(op),
            &Map::new(),
            context,
            VALIDATE_LIMITS,
        ) {
            Ok(returned) => returned,
            Err(LookupError::Missing(missing)) => return RulesVerdict::NamesMissingOp(missing),
            Err(LookupError::Invalid(invalid)) => {
                return RulesVerdict::Refused(RulesRejection::InvalidReference(invalid));
            }
        };
        match returned {
            Ok(Value::Bool(true)) => RulesVerdict::Accepted,
            Ok(returned) => RulesVerdict::Refused(RulesRejection::NotTrue(returned)),
            Err(error) => RulesVerdict::Refused(RulesRejection::Failed(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::{
        Author, EmptyTopic, GroupOp, InvalidReference, LookupError, MissingOp, OpHash,
        OperationLookup, RulesHash, RulesRejection, RulesVerdict, Tool, UnknownOpType, WrittenOp,
        testing::TestTool,
    };

    fn word_list(private: bool) -> TestTool {
        TestTool::new()
            .topic("words", private)
            .op(
                "words",
                "add-word",
                r#"{ "type": "object", "required": ["word"], "properties": { "word": { "type": "string" } }, "additionalProperties": false }"#,
                "export function validate(op) { return op.payload.word.trim().length > 0; }",
            )
            .op(
                "words",
                "mark-learned",
                r#"{ "type": "object", "required": ["word"] }"#,
                "export function validate(op, ctx) { return ctx.get(op.payload.word).type === 'add-word'; }",
            )
    }

    fn op(tool: &Tool, op_type: &str, payload: serde_json::Value) -> WrittenOp {
        WrittenOp {
            author: Author::fictional("marta"),
            op_type: op_type.to_string(),
            payload,
            blobs: Vec::new(),
            rules: tool.rules_hash(),
        }
    }

    struct PastWithOneWord;

    impl OperationLookup for PastWithOneWord {
        fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError> {
            if *hash == OpHash::of(b"refused") {
                return Err(InvalidReference::NamesRejectedOp(*hash).into());
            }
            if *hash != OpHash::of(b"word-hash") {
                return Err(MissingOp(*hash).into());
            }
            Ok(WrittenOp {
                author: Author::fictional("joan"),
                op_type: "add-word".to_string(),
                payload: json!({ "word": "poma" }),
                blobs: Vec::new(),
                rules: RulesHash::of(b"earlier rules"),
            })
        }

        fn get_log(&self, hash: &OpHash, _max_ops: usize) -> Result<Vec<WrittenOp>, LookupError> {
            Ok(vec![self.get(hash)?])
        }
    }

    #[test]
    fn the_payload_must_fit_the_schema() {
        let tool = word_list(false).compile();
        let fits = op(&tool, "add-word", json!({ "word": "poma" }));
        assert_eq!(
            tool.validate("words", &fits, &EmptyTopic),
            RulesVerdict::Accepted
        );
        for payload in [
            json!({ "word": 3 }),
            json!({ "word": "poma", "extra": true }),
        ] {
            let misfit = op(&tool, "add-word", payload);
            assert!(matches!(
                tool.validate("words", &misfit, &EmptyTopic),
                RulesVerdict::Refused(RulesRejection::Schema(_))
            ));
        }
    }

    #[test]
    fn unknown_topic_and_op_types_are_rejected() {
        let tool = word_list(false).compile();
        assert_eq!(
            tool.validate("songs", &op(&tool, "add-word", json!({})), &EmptyTopic),
            RulesVerdict::Refused(RulesRejection::UnknownOpType(UnknownOpType::TopicType(
                "songs".to_string()
            )))
        );
        assert!(matches!(
            tool.validate(
                "words",
                &op(&tool, "delete-everything", json!({})),
                &EmptyTopic
            ),
            RulesVerdict::Refused(RulesRejection::UnknownOpType(UnknownOpType::OpType { .. }))
        ));
    }

    #[test]
    fn validate_must_return_true() {
        let tool = word_list(false).compile();
        let blank = op(&tool, "add-word", json!({ "word": "  " }));
        assert_eq!(
            tool.validate("words", &blank, &EmptyTopic),
            RulesVerdict::Refused(RulesRejection::NotTrue(serde_json::Value::Bool(false)))
        );
    }

    #[test]
    fn validate_sees_what_its_context_answers_and_nothing_else() {
        let tool = word_list(false).compile();
        let known = op(
            &tool,
            "mark-learned",
            json!({ "word": OpHash::of(b"word-hash") }),
        );
        assert_eq!(
            tool.validate("words", &known, &PastWithOneWord),
            RulesVerdict::Accepted
        );

        let refused = op(
            &tool,
            "mark-learned",
            json!({ "word": OpHash::of(b"refused") }),
        );
        assert_eq!(
            tool.validate("words", &refused, &PastWithOneWord),
            RulesVerdict::Refused(RulesRejection::InvalidReference(
                InvalidReference::NamesRejectedOp(OpHash::of(b"refused"))
            ))
        );

        let no_hash = op(&tool, "mark-learned", json!({ "word": "poma" }));
        assert_eq!(
            tool.validate("words", &no_hash, &PastWithOneWord),
            RulesVerdict::Refused(RulesRejection::InvalidReference(
                InvalidReference::NamesNoOp("poma".to_string())
            ))
        );

        let missing = OpHash::of(b"not here yet");
        let waiting = op(&tool, "mark-learned", json!({ "word": missing }));
        assert_eq!(
            tool.validate("words", &waiting, &PastWithOneWord),
            RulesVerdict::NamesMissingOp(MissingOp(missing))
        );
    }

    #[test]
    fn validate_sees_no_hash_or_timestamp_of_any_operation() {
        let tool = word_list(false)
            .op(
                "words",
                "peek",
                r#"{ "type": "object", "required": ["word"] }"#,
                "export function validate(op, ctx) {
                    const seen = [op, ctx.get(op.payload.word), ...ctx.getLog(op.payload.word, 1)];
                    return seen.every(each => each.author !== undefined
                        && each.hash === undefined && each.timestamp === undefined);
                }",
            )
            .compile();
        let peek = op(&tool, "peek", json!({ "word": OpHash::of(b"word-hash") }));
        assert_eq!(
            tool.validate("words", &peek, &PastWithOneWord),
            RulesVerdict::Accepted
        );
    }

    #[test]
    fn no_operation_is_a_group_change() {
        let notified = word_list(true).notify(
            "words",
            "add-member",
            "export function notify() { return null; }",
        );
        for tool in [word_list(true).compile(), notified.compile()] {
            let forged = op(&tool, "add-member", json!({ "anything": 1 }));
            assert_eq!(
                tool.validate("words", &forged, &EmptyTopic),
                RulesVerdict::Refused(RulesRejection::GroupOp(GroupOp::AddMember))
            );
        }

        let public = word_list(false).compile();
        assert!(matches!(
            public.validate("words", &op(&public, "add-member", json!({})), &EmptyTopic),
            RulesVerdict::Refused(RulesRejection::UnknownOpType(_))
        ));
    }
}

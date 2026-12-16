use serde_json::{Map, Value, json};

use crate::{
    GroupOp, InvalidReference, MissingOp, OpRules, OpType, OpTypeLookup, RulesHash, SandboxError,
    SchemaMismatch, Tool, TopicContext, Unanswered, UnknownOpType, WrittenOp,
    rules::sandbox::VALIDATE_LIMITS,
};

/// Why a tool's rules refuse an operation or a short-lived message.
#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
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

impl Tool {
    /// What every node decides about `op`, by the rules it was written
    /// under, today's or earlier ones: it must fit the schema, and then only
    /// exactly `true` from `validate` accepts it. Refused if `validate`
    /// names what `context` holds to be no operation it may read, and no
    /// verdict while it names one `context` does not have: `context` must
    /// answer alike on every device, or two peers would disagree.
    pub fn validate(
        &self,
        topic_type: &str,
        op: &WrittenOp,
        context: &dyn TopicContext,
    ) -> Result<Result<(), Rejection>, MissingOp> {
        // Group changes reach the tool as p2panda's space events, never as
        // operations: one by such a name is somebody's forgery.
        let validate = match self.op_type(&op.rules, topic_type, &op.op_type) {
            Ok(OpTypeLookup::DefinedByTool(OpType {
                rules: OpRules::DefinedByTool { schema, validate },
                ..
            })) => match schema.check(&op.payload) {
                Ok(()) => validate,
                Err(mismatch) => return Ok(Err(Rejection::Schema(mismatch))),
            },
            Ok(
                OpTypeLookup::GroupManagement(group_op, _)
                | OpTypeLookup::DefinedByTool(&OpType {
                    rules: OpRules::GroupManagement(group_op),
                    ..
                }),
            ) => return Ok(Err(Rejection::GroupOp(group_op))),
            Err(unknown) => return Ok(Err(unknown.into())),
        };
        let verdict = match validate.call(
            "validate",
            &json!(op),
            &Map::new(),
            context,
            VALIDATE_LIMITS,
        ) {
            Ok(verdict) => verdict,
            Err(Unanswered::Missing(missing)) => return Err(missing),
            Err(Unanswered::Invalid(invalid)) => {
                return Ok(Err(Rejection::InvalidReference(invalid)));
            }
        };
        Ok(match verdict {
            Ok(Value::Bool(true)) => Ok(()),
            Ok(verdict) => Err(Rejection::NotTrue(verdict)),
            Err(error) => Err(Rejection::Failed(error)),
        })
    }

    /// A short-lived message against the rules with this hash.
    pub fn validate_ephemeral(
        &self,
        rules: &RulesHash,
        topic_type: &str,
        message_type: &str,
        payload: &Value,
    ) -> Result<(), Rejection> {
        self.ephemeral_schema(rules, topic_type, message_type)?
            .check(payload)
            .map_err(Rejection::Schema)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::{
        Author, GroupOp, InvalidReference, MissingOp, NoContext, OpHash, Rejection, RulesHash,
        Tool, TopicContext, Unanswered, UnknownOpType, WrittenOp,
    };

    /// A list of words, where `mark-learned` refers to an `add-word`.
    fn word_list(private: bool, extra_files: &[(&str, &str)]) -> Tool {
        let topic_config = format!(r#"{{ "private": {private} }}"#);
        let base = [
            (
                "manifest.json",
                r#"{ "name": "Paraules", "icon": "icon.svg" }"#,
            ),
            ("icon.svg", "<svg/>"),
            ("topics/words/topic.json", topic_config.as_str()),
            (
                "topics/words/ops/add-word/schema.json",
                r#"{ "type": "object", "required": ["word"], "properties": { "word": { "type": "string" } }, "additionalProperties": false }"#,
            ),
            (
                "topics/words/ops/add-word/validate.js",
                "export function validate(op) { return op.payload.word.trim().length > 0; }",
            ),
            (
                "topics/words/ops/mark-learned/schema.json",
                r#"{ "type": "object", "required": ["word"] }"#,
            ),
            (
                "topics/words/ops/mark-learned/validate.js",
                "export function validate(op, ctx) { return ctx.get(op.payload.word).type === 'add-word'; }",
            ),
        ];
        let files = base
            .iter()
            .chain(extra_files)
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect();
        crate::ToolBundle::new(files)
            .unwrap()
            .made_by_stand_in("the author")
            .compile()
            .unwrap()
    }

    fn op(tool: &Tool, op_type: &str, payload: serde_json::Value) -> WrittenOp {
        WrittenOp {
            author: Author::stand_in("marta"),
            op_type: op_type.to_string(),
            payload,
            blobs: Vec::new(),
            rules: tool.rules_hash(),
        }
    }

    /// A valid word and a refused operation: any other is missing.
    struct PastWithOneWord;

    impl TopicContext for PastWithOneWord {
        fn get(&self, hash: &OpHash) -> Result<WrittenOp, Unanswered> {
            if *hash == OpHash::of(b"refused") {
                return Err(InvalidReference::NamesRejectedOp(*hash).into());
            }
            if *hash != OpHash::of(b"word-hash") {
                return Err(MissingOp(*hash).into());
            }
            Ok(WrittenOp {
                author: Author::stand_in("joan"),
                op_type: "add-word".to_string(),
                payload: json!({ "word": "poma" }),
                blobs: Vec::new(),
                rules: RulesHash::of(b"earlier rules"),
            })
        }

        fn get_log(&self, hash: &OpHash, _max_ops: usize) -> Result<Vec<WrittenOp>, Unanswered> {
            Ok(vec![self.get(hash)?])
        }
    }

    #[test]
    fn the_payload_must_fit_the_schema() {
        let tool = word_list(false, &[]);
        let fits = op(&tool, "add-word", json!({ "word": "poma" }));
        assert_eq!(tool.validate("words", &fits, &NoContext), Ok(Ok(())));
        for payload in [
            json!({ "word": 3 }),
            json!({ "word": "poma", "extra": true }),
        ] {
            let misfit = op(&tool, "add-word", payload);
            assert!(matches!(
                tool.validate("words", &misfit, &NoContext),
                Ok(Err(Rejection::Schema(_)))
            ));
        }
    }

    #[test]
    fn unknown_topic_and_op_types_are_rejected() {
        let tool = word_list(false, &[]);
        assert_eq!(
            tool.validate("songs", &op(&tool, "add-word", json!({})), &NoContext),
            Ok(Err(Rejection::UnknownOpType(UnknownOpType::TopicType(
                "songs".to_string()
            ))))
        );
        assert!(matches!(
            tool.validate(
                "words",
                &op(&tool, "delete-everything", json!({})),
                &NoContext
            ),
            Ok(Err(Rejection::UnknownOpType(UnknownOpType::OpType { .. })))
        ));
    }

    #[test]
    fn validate_must_return_true() {
        let tool = word_list(false, &[]);
        let blank = op(&tool, "add-word", json!({ "word": "  " }));
        assert_eq!(
            tool.validate("words", &blank, &NoContext),
            Ok(Err(Rejection::NotTrue(serde_json::Value::Bool(false))))
        );
    }

    #[test]
    fn validate_sees_what_its_context_answers_and_nothing_else() {
        let tool = word_list(false, &[]);
        let known = op(
            &tool,
            "mark-learned",
            json!({ "word": OpHash::of(b"word-hash") }),
        );
        assert_eq!(tool.validate("words", &known, &PastWithOneWord), Ok(Ok(())));

        let refused = op(
            &tool,
            "mark-learned",
            json!({ "word": OpHash::of(b"refused") }),
        );
        assert_eq!(
            tool.validate("words", &refused, &PastWithOneWord),
            Ok(Err(Rejection::InvalidReference(
                InvalidReference::NamesRejectedOp(OpHash::of(b"refused"))
            )))
        );

        let no_hash = op(&tool, "mark-learned", json!({ "word": "poma" }));
        assert_eq!(
            tool.validate("words", &no_hash, &PastWithOneWord),
            Ok(Err(Rejection::InvalidReference(
                InvalidReference::NamesNoOp("poma".to_string())
            )))
        );

        let missing = OpHash::of(b"not here yet");
        let waiting = op(&tool, "mark-learned", json!({ "word": missing }));
        assert_eq!(
            tool.validate("words", &waiting, &PastWithOneWord),
            Err(MissingOp(missing))
        );
    }

    #[test]
    fn validate_sees_no_hash_or_timestamp_of_any_operation() {
        let peeking = [
            (
                "topics/words/ops/peek/schema.json",
                r#"{ "type": "object", "required": ["word"] }"#,
            ),
            (
                "topics/words/ops/peek/validate.js",
                "export function validate(op, ctx) {
                    const seen = [op, ctx.get(op.payload.word), ...ctx.getLog(op.payload.word, 1)];
                    return seen.every(each => each.author !== undefined
                        && each.hash === undefined && each.timestamp === undefined);
                }",
            ),
        ];
        let tool = word_list(false, &peeking);
        let peek = op(&tool, "peek", json!({ "word": OpHash::of(b"word-hash") }));
        assert_eq!(tool.validate("words", &peek, &PastWithOneWord), Ok(Ok(())));
    }

    #[test]
    fn no_operation_is_a_group_change() {
        let notified = [(
            "topics/words/ops/add-member/notify.js",
            "export function notify() { return null; }",
        )];
        for tool in [word_list(true, &[]), word_list(true, &notified)] {
            let forged = op(&tool, "add-member", json!({ "anything": 1 }));
            assert_eq!(
                tool.validate("words", &forged, &NoContext),
                Ok(Err(Rejection::GroupOp(GroupOp::AddMember)))
            );
        }

        let public = word_list(false, &[]);
        assert!(matches!(
            public.validate("words", &op(&public, "add-member", json!({})), &NoContext),
            Ok(Err(Rejection::UnknownOpType(_)))
        ));
    }
}

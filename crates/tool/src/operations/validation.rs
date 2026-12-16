use serde_json::{Map, Value, json};

use crate::{
    Op, OpRules, OpType, OpTypeLookup, RulesHash, SandboxError, SchemaMismatch, Tool, TopicContext,
    UnknownOpType, rules::sandbox::VALIDATE_LIMITS,
};

/// Why a tool's rules refuse an operation or a short-lived message.
#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum Rejection {
    #[error(transparent)]
    UnknownOpType(#[from] UnknownOpType),
    #[error(
        "{0} changes who is in a private topic, which only the app does: a tool can't write it"
    )]
    GroupOp(String),
    #[error("the payload does not fit the schema: {0}")]
    Schema(SchemaMismatch),
    #[error("validate returned {0} instead of true")]
    NotTrue(Value),
    #[error("validate {0}")]
    Failed(SandboxError),
}

impl Tool {
    /// What every node decides about `op`, by the rules it was written
    /// under, today's or earlier ones: it must fit the schema, and then only
    /// exactly `true` from `validate` accepts it. `context` must only answer
    /// for operations in the `CausalPast` of `op`: anything else would let
    /// two peers disagree.
    pub fn validate(
        &self,
        topic_type: &str,
        op: &Op,
        context: &dyn TopicContext,
    ) -> Result<(), Rejection> {
        // Group changes reach the tool as p2panda's space events, never as
        // operations: one by such a name is somebody's forgery.
        let OpTypeLookup::DefinedByTool(OpType {
            rules: OpRules::DefinedByTool { schema, validate },
            ..
        }) = self.op_type(&op.rules, topic_type, &op.op_type)?
        else {
            return Err(Rejection::GroupOp(op.op_type.clone()));
        };
        schema.check(&op.payload).map_err(Rejection::Schema)?;
        let verdict = validate
            .call(
                "validate",
                &json!(op),
                &Map::new(),
                context,
                VALIDATE_LIMITS,
            )
            .map_err(Rejection::Failed)?;
        if verdict == Value::Bool(true) {
            Ok(())
        } else {
            Err(Rejection::NotTrue(verdict))
        }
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
        Author, NoContext, Op, OpHash, Rejection, SandboxError, Tool, TopicContext, UnknownOpType,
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

    fn op(tool: &Tool, op_type: &str, payload: serde_json::Value) -> Op {
        Op {
            hash: OpHash::of(b"op-hash"),
            author: Author::stand_in("marta"),
            timestamp: 1,
            op_type: op_type.to_string(),
            payload,
            blobs: Vec::new(),
            rules: tool.rules_hash(),
        }
    }

    struct PastWithOneWord;

    impl TopicContext for PastWithOneWord {
        fn get(&self, hash: &OpHash) -> Option<serde_json::Value> {
            (*hash == OpHash::of(b"word-hash"))
                .then(|| json!({ "type": "add-word", "payload": { "word": "poma" } }))
        }

        fn get_log(&self, _hash: &OpHash, _max_ops: usize) -> Vec<serde_json::Value> {
            Vec::new()
        }
    }

    #[test]
    fn the_payload_must_fit_the_schema() {
        let tool = word_list(false, &[]);
        let fits = op(&tool, "add-word", json!({ "word": "poma" }));
        assert_eq!(tool.validate("words", &fits, &NoContext), Ok(()));
        for payload in [
            json!({ "word": 3 }),
            json!({ "word": "poma", "extra": true }),
        ] {
            let misfit = op(&tool, "add-word", payload);
            assert!(matches!(
                tool.validate("words", &misfit, &NoContext),
                Err(Rejection::Schema(_))
            ));
        }
    }

    #[test]
    fn unknown_topic_and_op_types_are_rejected() {
        let tool = word_list(false, &[]);
        assert_eq!(
            tool.validate("songs", &op(&tool, "add-word", json!({})), &NoContext),
            Err(Rejection::UnknownOpType(UnknownOpType::TopicType(
                "songs".to_string()
            )))
        );
        assert!(matches!(
            tool.validate(
                "words",
                &op(&tool, "delete-everything", json!({})),
                &NoContext
            ),
            Err(Rejection::UnknownOpType(UnknownOpType::OpType { .. }))
        ));
    }

    #[test]
    fn validate_must_return_true() {
        let tool = word_list(false, &[]);
        let blank = op(&tool, "add-word", json!({ "word": "  " }));
        assert_eq!(
            tool.validate("words", &blank, &NoContext),
            Err(Rejection::NotTrue(serde_json::Value::Bool(false)))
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
        assert_eq!(tool.validate("words", &known, &PastWithOneWord), Ok(()));

        let elsewhere = op(
            &tool,
            "mark-learned",
            json!({ "word": OpHash::of(b"somewhere-else") }),
        );
        assert!(matches!(
            tool.validate("words", &elsewhere, &PastWithOneWord),
            Err(Rejection::Failed(SandboxError::Threw(_)))
        ));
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
                Err(Rejection::GroupOp("add-member".to_string()))
            );
        }

        let public = word_list(false, &[]);
        assert!(matches!(
            public.validate("words", &op(&public, "add-member", json!({})), &NoContext),
            Err(Rejection::UnknownOpType(_))
        ));
    }
}

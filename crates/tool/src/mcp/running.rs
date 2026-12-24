use serde_json::Value;

use super::{Answer, Effect};
use crate::{SandboxError, SchemaMismatch, rules::sandbox::Limits};

/// Only one device runs it, for the person who asked: unlike a rule's, these
/// can change.
const LIMITS: Limits = Limits {
    steps: 2_000,
    memory_bytes: 64 * 1024 * 1024,
};

const READING: [&str; 8] = [
    "me",
    "topic",
    "listTopics",
    "allLogsForTopic",
    "getLog",
    "getLogByTimestamp",
    "callOne",
    "callAll",
];
const CREATE_OPERATION: &str = "createOperation";

/// What answers the calls a definition's code makes through its `ctx`, each
/// a method of the tool API and its arguments. What it refuses is thrown in
/// the code.
pub trait ContextMethods {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, String>;
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    #[error("what was asked does not fit the input schema: {0}")]
    Input(SchemaMismatch),
    #[error("the code that answers {0}")]
    Code(#[from] SandboxError),
    #[error("what the code answered does not fit the output schema: {0}")]
    Output(SchemaMismatch),
}

impl Answer {
    /// Runs the code on `input` and gives its output.
    pub fn run(&self, input: &Value, calls: &dyn ContextMethods) -> Result<Value, RunError> {
        self.definition
            .input
            .check(input)
            .map_err(RunError::Input)?;
        let mut methods = READING.to_vec();
        if self.definition.effect != Effect::Reads {
            methods.push(CREATE_OPERATION);
        }
        let output = self
            .script
            .call_with_methods("call", input, &methods, calls, LIMITS)?;
        self.definition
            .output
            .check_in_private(&output)
            .map_err(RunError::Output)?;
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use serde_json::json;

    use super::*;
    use crate::testing::{TestTool, definition};

    /// Answers every call with its own name, and keeps them.
    #[derive(Default)]
    struct Echo(RefCell<Vec<(String, Vec<Value>)>>);

    impl ContextMethods for Echo {
        fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, String> {
            self.0.borrow_mut().push((method.to_string(), args));
            match method {
                "topic" => Err("no such topic".to_string()),
                _ => Ok(json!({ "answered": method })),
            }
        }
    }

    fn run_as(annotations: Value, source: &str, calls: &Echo) -> Result<Value, RunError> {
        let mut definition = definition("ask", annotations);
        definition["inputSchema"] = json!({ "type": "object", "required": ["from"] });
        definition["outputSchema"] = json!({ "type": "object", "required": ["meals"] });
        let tool = TestTool::new()
            .answers("ask", &definition, source)
            .compile();
        let answer = tool.answers().values().next().unwrap();
        answer.run(&json!({ "from": 3 }), calls)
    }

    fn run(source: &str, calls: &Echo) -> Result<Value, RunError> {
        run_as(json!({ "readOnlyHint": true }), source, calls)
    }

    #[test]
    fn the_code_reads_through_ctx_and_what_it_returns_is_the_output() {
        let calls = Echo::default();
        let output = run(
            "export function call(input, ctx) {
                const log = ctx.getLog('t', 'l', 0, input.from);
                return { meals: [log.answered, ctx.callAll('x', { a: [1] }, undefined).answered] };
            }",
            &calls,
        );
        assert_eq!(output, Ok(json!({ "meals": ["getLog", "callAll"] })));
        let expected = [
            (
                "getLog".to_string(),
                vec![json!("t"), json!("l"), json!(0), json!(3)],
            ),
            (
                "callAll".to_string(),
                vec![json!("x"), json!({ "a": [1] }), Value::Null],
            ),
        ];
        assert_eq!(*calls.0.borrow(), expected);
    }

    #[test]
    fn a_refused_call_is_thrown_in_the_code() {
        let caught = run(
            "export function call(input, ctx) {
                try { ctx.topic('meals'); } catch (error) { return { meals: error.message }; }
            }",
            &Echo::default(),
        );
        assert_eq!(caught, Ok(json!({ "meals": "no such topic" })));
        let uncaught = run(
            "export function call(input, ctx) { return ctx.topic('meals'); }",
            &Echo::default(),
        );
        let threw = SandboxError::Threw("no such topic".to_string());
        assert_eq!(uncaught, Err(RunError::Code(threw)));
    }

    #[test]
    fn only_a_definition_that_writes_can_create_operations() {
        let source =
            "export function call(input, ctx) { return { meals: typeof ctx.createOperation }; }";
        let calls = Echo::default();
        assert_eq!(run(source, &calls), Ok(json!({ "meals": "undefined" })));
        let adds = json!({ "destructiveHint": false });
        assert_eq!(
            run_as(adds, source, &calls),
            Ok(json!({ "meals": "function" }))
        );
    }

    #[test]
    fn what_goes_in_and_comes_out_fits_the_definition() {
        let calls = Echo::default();
        let output = run("export function call() { return {}; }", &calls);
        assert!(matches!(output, Err(RunError::Output(_))), "{output:?}");

        let tool = TestTool::new()
            .answers(
                "ask",
                &{
                    let mut asks = definition("ask", json!({}));
                    asks["inputSchema"] = json!({ "type": "object", "required": ["from"] });
                    asks
                },
                "export function call() { return {}; }",
            )
            .compile();
        let answer = tool.answers().values().next().unwrap();
        let refused = answer.run(&json!({}), &calls);
        assert!(matches!(refused, Err(RunError::Input(_))), "{refused:?}");
    }

    #[test]
    fn output_that_does_not_fit_is_not_shown_to_who_asked() {
        let mut lists_meals = definition("ask", json!({ "readOnlyHint": true }));
        lists_meals["outputSchema"] = json!({
            "type": "object",
            "properties": { "meals": { "type": "number" } },
        });
        let source = "export function call() { return { meals: 'secret soup' }; }";
        let tool = TestTool::new()
            .answers("ask", &lists_meals, source)
            .compile();
        let answer = tool.answers().values().next().unwrap();
        let refused = answer.run(&json!({}), &Echo::default()).unwrap_err();
        let why = refused.to_string();
        assert!(why.contains("/meals") && !why.contains("soup"), "{why}");
    }
}

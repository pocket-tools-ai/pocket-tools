use std::{
    cell::{Cell, RefCell},
    time::Instant,
};

use serde_json::Value;

use super::ToolFunction;
use crate::{
    SandboxError, SchemaMismatch, ToolTexts, TopicId,
    api::{ApiCall, CallToOtherTools, CreateOperationOptions, HostCall, NodeCall},
    sandbox::Limits,
};

/// Unlike a rule's, these can change: only one device runs the code.
const STEPS: u64 = 2_000;
const MEMORY_BYTES: usize = 64 * 1024 * 1024;

const MAX_OPERATIONS: usize = 100;

const TRANSLATE: &str = "translate";
const CTX_METHODS_THAT_READ: [&str; 10] = [
    TRANSLATE,
    "me",
    "topic",
    "listTopics",
    "allLogsForTopic",
    "getLog",
    "getLogByTimestamp",
    "readBlob",
    "callOne",
    "callAll",
];
const CREATE_OPERATION: &str = "createOperation";

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    #[error("what the call says does not fit the input schema: {0}")]
    Input(SchemaMismatch),
    #[error("the code that answers {0}")]
    Code(#[from] SandboxError),
    #[error("what the code answered does not fit the output schema: {0}")]
    Output(SchemaMismatch),
    #[error("a call it made to other tools stopped it")]
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OtherToolsError {
    /// Thrown in the code, which can catch it.
    Failed(String),
    /// Ends the code even if it catches it: all of it is executed again later.
    Stop,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExecutedCall {
    pub output: Value,
    /// Not created yet: whoever executes the call creates all or none.
    pub operations_to_create: Vec<OperationToCreate>,
}

/// Without blobs: the caller has none that this tool could read.
#[derive(Clone, Debug, PartialEq)]
pub struct OperationToCreate {
    pub topic_id: TopicId,
    pub op_type: String,
    pub payload: Value,
}

impl From<OperationToCreate> for HostCall {
    fn from(operation: OperationToCreate) -> Self {
        HostCall::CreateOperation {
            topic_id: operation.topic_id,
            op_type: operation.op_type,
            payload: operation.payload,
            options: CreateOperationOptions::default(),
        }
    }
}

impl ToolFunction {
    pub fn execute(
        &self,
        input: &Value,
        node: &dyn Fn(NodeCall) -> Result<Value, String>,
        other_tools: &dyn Fn(CallToOtherTools) -> Result<Value, OtherToolsError>,
        texts: &ToolTexts,
        deadline: Instant,
    ) -> Result<ExecutedCall, CallError> {
        let ToolFunction { definition, script } = self;
        definition.input.check(input).map_err(CallError::Input)?;
        let mut methods = CTX_METHODS_THAT_READ.to_vec();
        if !definition.is_read_only() {
            methods.push(CREATE_OPERATION);
        }
        let operations_to_create = RefCell::default();
        let is_stopped = Cell::new(false);
        let answer_method = |method: &str, args: Vec<Value>| {
            if is_stopped.get() {
                return Err("stopped".into());
            }
            // The sandbox looks at the clock only once in a while.
            if deadline <= Instant::now() {
                return Err(SandboxError::OutOfTime.to_string());
            }
            if method == TRANSLATE {
                return texts.answer_translate(&args);
            }
            match ApiCall::parse(method, &args)? {
                ApiCall::ToOtherTools(call) => other_tools(call).map_err(|error| match error {
                    OtherToolsError::Failed(why) => why,
                    OtherToolsError::Stop => {
                        is_stopped.set(true);
                        "stopped".to_string()
                    }
                }),
                ApiCall::HttpRequest(_) | ApiCall::ExternalPage(_) => {
                    Err("a function has no network".to_string())
                }
                ApiCall::ToOwnCode(_) => Err("only the tool's page can call this".to_string()),
                ApiCall::ClonedFrom => Err("only the tool's page is told this".to_string()),
                ApiCall::ToNode(NodeCall::Host(HostCall::CreateOperation {
                    topic_id,
                    op_type,
                    payload,
                    options,
                })) => {
                    if !options.blobs.is_empty() {
                        return Err("an operation written for another tool can't name blobs".into());
                    }
                    let operation = OperationToCreate {
                        topic_id,
                        op_type,
                        payload,
                    };
                    add_operation_to_create(&operations_to_create, operation)
                }
                ApiCall::ToNode(call) => node(call),
            }
        };
        let limits = Limits {
            steps: STEPS,
            memory_bytes: MEMORY_BYTES,
            deadline: Some(deadline),
        };
        let returned = script.call_with_methods("call", input, &methods, &answer_method, limits);
        if is_stopped.get() {
            return Err(CallError::Stopped);
        }
        let output = returned?;
        definition
            .output
            .check_without_revealing_values(&output)
            .map_err(CallError::Output)?;
        Ok(ExecutedCall {
            output,
            operations_to_create: operations_to_create.into_inner(),
        })
    }
}

fn add_operation_to_create(
    operations_to_create: &RefCell<Vec<OperationToCreate>>,
    operation: OperationToCreate,
) -> Result<Value, String> {
    let mut operations_to_create = operations_to_create.borrow_mut();
    if operations_to_create.len() == MAX_OPERATIONS {
        return Err(format!("it may write {MAX_OPERATIONS} operations at once"));
    }
    operations_to_create.push(operation);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::*;
    use crate::testing::{TestTool, definition};

    const TOPIC: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

    fn answer(call: NodeCall) -> Result<Value, String> {
        match call {
            NodeCall::Host(HostCall::Topic { topic_type, .. }) if topic_type == "gone" => {
                Err("no such topic".to_string())
            }
            NodeCall::Host(HostCall::Topic { .. }) => Ok(json!(TOPIC)),
            NodeCall::Host(HostCall::Me {}) => Ok(json!("joan")),
            _ => Err("not in these tests".to_string()),
        }
    }

    fn answer_other_tools(call: CallToOtherTools) -> Result<Value, OtherToolsError> {
        match call {
            CallToOtherTools::CallAll { name, .. } if name == "stop" => Err(OtherToolsError::Stop),
            CallToOtherTools::CallAll { name, input } => Ok(json!([name, input])),
            CallToOtherTools::CallOne { .. } => call
                .result_when_no_tool_answers()
                .map_err(OtherToolsError::Failed),
        }
    }

    fn execute(function: &ToolFunction, input: Value) -> Result<ExecutedCall, CallError> {
        let deadline = Instant::now() + Duration::from_secs(2);
        function.execute(
            &input,
            &answer,
            &answer_other_tools,
            &ToolTexts::default(),
            deadline,
        )
    }

    fn function_of(annotations: Value, source: &str) -> ToolFunction {
        let mut definition = definition("ask", annotations);
        definition["inputSchema"] = json!({ "type": "object", "required": ["from"] });
        definition["outputSchema"] = json!({
            "type": "object",
            "required": ["meals"],
            "properties": { "meals": { "type": ["string", "array"] } },
        });
        let tool = TestTool::new()
            .function("ask", &definition, source)
            .compile();
        tool.functions().values().next().unwrap().clone()
    }

    fn output_of(annotations: Value, source: &str) -> Result<Value, CallError> {
        let executed = execute(&function_of(annotations, source), json!({ "from": 3 }));
        executed.map(|executed| executed.output)
    }

    fn reads() -> Value {
        json!({ "readOnlyHint": true })
    }

    fn adds() -> Value {
        json!({ "destructiveHint": false })
    }

    #[test]
    fn the_code_reads_through_ctx_and_what_it_returns_is_the_output() {
        let output = output_of(
            reads(),
            "export function call(input, ctx) {
                return { meals: [ctx.me(), ctx.callAll('x', { from: input.from })] };
            }",
        );
        let expected = json!({ "meals": ["joan", ["x", { "from": 3 }]] });
        assert_eq!(output, Ok(expected));
    }

    #[test]
    fn a_refused_call_is_thrown_in_the_code() {
        let caught = output_of(
            reads(),
            "export function call(input, ctx) {
                try { ctx.topic('gone'); } catch (error) { return { meals: error.message }; }
            }",
        );
        assert_eq!(caught, Ok(json!({ "meals": "no such topic" })));
        let uncaught = output_of(
            reads(),
            "export function call(input, ctx) { return ctx.topic('gone'); }",
        );
        let threw = SandboxError::Threw("no such topic".to_string());
        assert_eq!(uncaught, Err(CallError::Code(threw)));
    }

    #[test]
    fn only_a_definition_that_writes_can_create_operations() {
        let source =
            "export function call(input, ctx) { return { meals: typeof ctx.createOperation }; }";
        let undefined = Ok(json!({ "meals": "undefined" }));
        assert_eq!(output_of(reads(), source), undefined);
        let function = Ok(json!({ "meals": "function" }));
        assert_eq!(output_of(adds(), source), function);
    }

    #[test]
    fn the_operations_it_creates_are_held_back() {
        let source = "export function call(input, ctx) {
            ctx.createOperation(ctx.topic('items'), 'add-item', { text: 'pa' });
            return { meals: [] };
        }";
        let executed = execute(&function_of(adds(), source), json!({ "from": 3 })).unwrap();
        let expected = OperationToCreate {
            topic_id: TOPIC.parse().unwrap(),
            op_type: "add-item".to_string(),
            payload: json!({ "text": "pa" }),
        };
        assert_eq!(executed.operations_to_create, [expected]);
    }

    #[test]
    fn what_goes_in_and_comes_out_fits_the_definition() {
        let returns_nothing = "export function call() { return {}; }";
        let output = output_of(reads(), returns_nothing);
        assert!(matches!(output, Err(CallError::Output(_))), "{output:?}");
        let refused = execute(&function_of(reads(), returns_nothing), json!({}));
        assert!(matches!(refused, Err(CallError::Input(_))), "{refused:?}");
    }

    #[test]
    fn output_that_does_not_fit_is_not_shown_to_who_asked() {
        let source = "export function call() { return { meals: { secret: 'soup' } }; }";
        let why = output_of(reads(), source).unwrap_err().to_string();
        assert!(why.contains("/meals") && !why.contains("soup"), "{why}");
    }

    #[test]
    fn code_that_catches_a_stop_is_stopped_all_the_same() {
        let source = "export function call(input, ctx) {
            try { ctx.callAll('stop', {}); } catch { }
            ctx.createOperation(ctx.topic('items'), 'add-item', {});
            return { meals: [] };
        }";
        assert_eq!(output_of(adds(), source), Err(CallError::Stopped));
    }

    #[test]
    fn the_code_has_until_the_deadline_to_return() {
        let slow = "export function call(input, ctx) {
            for (;;) try { ctx.me(); } catch { }
        }";
        let function = function_of(reads(), slow);
        let deadline = Instant::now() + Duration::from_millis(50);
        let me = |_| {
            std::thread::sleep(Duration::from_millis(10));
            Ok(json!("joan"))
        };
        let late = function.execute(
            &json!({ "from": 3 }),
            &me,
            &answer_other_tools,
            &ToolTexts::default(),
            deadline,
        );
        assert_eq!(late, Err(CallError::Code(SandboxError::OutOfTime)));
        assert!(deadline.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn a_function_says_things_in_the_language_of_the_person() {
        let source =
            "export function call(input, ctx) { return { said: ctx.translate('someone') }; }";
        let tool = TestTool::new()
            .file(
                "manifest.json",
                r#"{ "name": "Despeses", "icon": "icon.svg", "language": "ca", "translations": { "en": {} } }"#,
            )
            .file("translations/ca.json", r#"{ "messages": { "someone": "algú" } }"#)
            .file(
                "translations/en.json",
                r#"{ "messages": { "someone": "someone" }, "functionTitles": { "who": "Who" } }"#,
            )
            .function("who", &definition("who", json!({ "readOnlyHint": true })), source)
            .compile();
        let deadline = Instant::now() + Duration::from_secs(2);
        for (language, said) in [("ca", "algú"), ("en", "someone")] {
            let texts = tool.texts_for(&[language].into_iter().collect());
            let who = &tool.functions()["who"];
            let executed = who.execute(&json!({}), &answer, &answer_other_tools, &texts, deadline);
            assert_eq!(executed.unwrap().output, json!({ "said": said }));
        }
    }
}

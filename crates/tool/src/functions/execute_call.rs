use std::cell::RefCell;

use serde_json::Value;

use super::ToolFunction;
use crate::{
    SandboxError, SchemaMismatch, TopicId,
    api::{ApiCall, CallToOtherTools, CreateOperationOptions, HostCall, NodeCall},
    sandbox::Limits,
};

/// Only one device runs it, for the person who asked: unlike a rule's, these
/// can change.
const LIMITS: Limits = Limits {
    steps: 2_000,
    memory_bytes: 64 * 1024 * 1024,
};

/// More than the code of any tool should write at once.
const MAX_OPERATIONS: usize = 100;

/// What the `ctx` of any function has.
const CTX_METHODS_THAT_READ: [&str; 8] = [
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

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    #[error("what the call says does not fit the input schema: {0}")]
    Input(SchemaMismatch),
    #[error("the code that answers {0}")]
    Code(#[from] SandboxError),
    #[error("what the code answered does not fit the output schema: {0}")]
    Output(SchemaMismatch),
}

/// What the code of a function gave.
#[derive(Clone, Debug, PartialEq)]
pub struct ExecutedCall {
    pub output: Value,
    /// Nobody has created them yet: whoever executes the call creates all of
    /// them or none.
    pub operations_to_create: Vec<OperationToCreate>,
}

/// It names no blobs: the caller has none that this tool could read.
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
    /// Runs the code on `input`. `node` answers what it calls on its own
    /// node and `other_tools` what it calls on others: what they refuse is
    /// thrown in the code.
    pub fn execute(
        &self,
        input: &Value,
        node: &dyn Fn(NodeCall) -> Result<Value, String>,
        other_tools: &dyn Fn(CallToOtherTools) -> Result<Value, String>,
    ) -> Result<ExecutedCall, CallError> {
        let ToolFunction { definition, script } = self;
        definition.input.check(input).map_err(CallError::Input)?;
        let mut methods = CTX_METHODS_THAT_READ.to_vec();
        if !definition.is_read_only() {
            methods.push(CREATE_OPERATION);
        }
        let operations_to_create = RefCell::default();
        let answer_method = |method: &str, args: Vec<Value>| match ApiCall::parse(method, &args)? {
            ApiCall::ToOtherTools(call) => other_tools(call),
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
                hold_back(&operations_to_create, operation)
            }
            ApiCall::ToNode(call) => node(call),
        };
        let output = script.call_with_methods("call", input, &methods, &answer_method, LIMITS)?;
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

fn hold_back(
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
    use serde_json::json;

    use super::*;
    use crate::testing::{TestTool, definition};

    const TOPIC: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

    /// Every topic is there but the one called `gone`.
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

    fn answer_other_tools(call: CallToOtherTools) -> Result<Value, String> {
        match call {
            CallToOtherTools::CallAll { name, input } => Ok(json!([name, input])),
            CallToOtherTools::CallOne { .. } => call.result_when_no_tool_answers(),
        }
    }

    fn execute(function: &ToolFunction, input: Value) -> Result<ExecutedCall, CallError> {
        function.execute(&input, &answer, &answer_other_tools)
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
}

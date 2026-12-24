use std::cell::RefCell;

use serde_json::Value;

use super::ExposedDefinition;
use crate::{
    SandboxError, SchemaMismatch,
    api::{Call, HostCall, OtherToolsCall},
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

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    #[error("what the call says does not fit the input schema: {0}")]
    Input(SchemaMismatch),
    #[error("the code that answers {0}")]
    Code(#[from] SandboxError),
    #[error("what the code answered does not fit the output schema: {0}")]
    Output(SchemaMismatch),
}

/// Runs the code of `exposed` on `input`, with `answer` answering what
/// it calls for its own tool and `answer_other_tools` what it calls on
/// others: what they refuse is thrown in the code. Gives its output and each
/// `createOperation` it made, which nobody has run yet: whoever executes the
/// call runs all of them or none.
pub fn execute_call(
    exposed: &ExposedDefinition,
    input: &Value,
    answer: &dyn Fn(Call) -> Result<Value, String>,
    answer_other_tools: &dyn Fn(OtherToolsCall) -> Result<Value, String>,
) -> Result<(Value, Vec<HostCall>), CallError> {
    let ExposedDefinition { definition, script } = exposed;
    definition.input.check(input).map_err(CallError::Input)?;
    let mut methods = READING.to_vec();
    if !definition.is_read_only() {
        methods.push(CREATE_OPERATION);
    }
    let create_operations = RefCell::default();
    let answer_method = |method: &str, args: Vec<Value>| {
        if let Some(call) = OtherToolsCall::parse(method, &args) {
            return answer_other_tools(call?);
        }
        match Call::parse(method, &args)? {
            Call::Host(create_operation @ HostCall::CreateOperation { .. }) => {
                hold_back(&create_operations, create_operation)
            }
            call => answer(call),
        }
    };
    let output = script.call_with_methods("call", input, &methods, &answer_method, LIMITS)?;
    definition
        .output
        .check_in_private(&output)
        .map_err(CallError::Output)?;
    Ok((output, create_operations.into_inner()))
}

fn hold_back(
    create_operations: &RefCell<Vec<HostCall>>,
    create_operation: HostCall,
) -> Result<Value, String> {
    if let HostCall::CreateOperation { options, .. } = &create_operation
        && !options.blobs.is_empty()
    {
        return Err("an operation written for another tool can't name blobs".into());
    }
    let mut create_operations = create_operations.borrow_mut();
    if create_operations.len() == MAX_OPERATIONS {
        return Err(format!("it may write {MAX_OPERATIONS} operations at once"));
    }
    create_operations.push(create_operation);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::api::CreateOperationOptions;
    use crate::testing::{TestTool, definition};

    const TOPIC: &str = "00000000000000000000000000000000000000000000000000000000000000aa";

    /// Every topic is there but the one called `gone`.
    fn answer(call: Call) -> Result<Value, String> {
        match call {
            Call::Host(HostCall::Topic { topic_type, .. }) if topic_type == "gone" => {
                Err("no such topic".to_string())
            }
            Call::Host(HostCall::Topic { .. }) => Ok(json!(TOPIC)),
            Call::Host(HostCall::Me {}) => Ok(json!("joan")),
            _ => Err("not in these tests".to_string()),
        }
    }

    fn answer_other_tools(call: OtherToolsCall) -> Result<Value, String> {
        match call {
            OtherToolsCall::CallAll { name, input } => Ok(json!([name, input])),
            OtherToolsCall::CallOne { .. } => call.answered_by_nobody(),
        }
    }

    fn execute(
        exposed: &ExposedDefinition,
        input: Value,
    ) -> Result<(Value, Vec<HostCall>), CallError> {
        execute_call(exposed, &input, &answer, &answer_other_tools)
    }

    fn exposing(annotations: Value, source: &str) -> ExposedDefinition {
        let mut definition = definition("ask", annotations);
        definition["inputSchema"] = json!({ "type": "object", "required": ["from"] });
        definition["outputSchema"] = json!({
            "type": "object",
            "required": ["meals"],
            "properties": { "meals": { "type": ["string", "array"] } },
        });
        let tool = TestTool::new()
            .exposes("ask", &definition, source)
            .compile();
        tool.exposed().values().next().unwrap().clone()
    }

    fn output_of(annotations: Value, source: &str) -> Result<Value, CallError> {
        let executed = execute(&exposing(annotations, source), json!({ "from": 3 }));
        executed.map(|(output, _)| output)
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
        let (_, held_back) = execute(&exposing(adds(), source), json!({ "from": 3 })).unwrap();
        let expected = HostCall::CreateOperation {
            topic_id: TOPIC.parse().unwrap(),
            op_type: "add-item".to_string(),
            payload: json!({ "text": "pa" }),
            options: CreateOperationOptions::default(),
        };
        assert_eq!(held_back, [expected]);
    }

    #[test]
    fn what_goes_in_and_comes_out_fits_the_definition() {
        let returns_nothing = "export function call() { return {}; }";
        let output = output_of(reads(), returns_nothing);
        assert!(matches!(output, Err(CallError::Output(_))), "{output:?}");
        let refused = execute(&exposing(reads(), returns_nothing), json!({}));
        assert!(matches!(refused, Err(CallError::Input(_))), "{refused:?}");
    }

    #[test]
    fn output_that_does_not_fit_is_not_shown_to_who_asked() {
        let source = "export function call() { return { meals: { secret: 'soup' } }; }";
        let why = output_of(reads(), source).unwrap_err().to_string();
        assert!(why.contains("/meals") && !why.contains("soup"), "{why}");
    }
}

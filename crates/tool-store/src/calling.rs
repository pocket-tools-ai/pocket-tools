//! Calling a definition over whatever holds its tool's data: see
//! `docs/bridged-calls.md`.

use std::cell::RefCell;

use serde_json::{Value, json};
use tool::mcp::{CallContext, CallError, ExposedDefinition};

use crate::{Call, HostCall, OtherToolsCall};

/// More than the code of any tool should write at once.
const MAX_OPERATIONS: usize = 100;

/// Runs the code of `definition` on `input`, with `read` answering what it
/// reads of its tool and `call_other_tools` what it calls on others. Gives its output and each `createOperation` it made, which nobody
/// has run yet: whoever calls runs all of them or none.
pub fn call_definition(
    definition: &ExposedDefinition,
    input: &Value,
    read: &dyn Fn(Call) -> Result<Value, String>,
    call_other_tools: &dyn Fn(OtherToolsCall) -> Result<Value, String>,
) -> Result<(Value, Vec<HostCall>), CallError> {
    let context = WritesLater {
        read,
        call_other_tools,
        create_operations: RefCell::default(),
    };
    let output = definition.call(input, &context)?;
    Ok((output, context.create_operations.into_inner()))
}

struct WritesLater<'a> {
    read: &'a dyn Fn(Call) -> Result<Value, String>,
    call_other_tools: &'a dyn Fn(OtherToolsCall) -> Result<Value, String>,
    create_operations: RefCell<Vec<HostCall>>,
}

impl CallContext for WritesLater<'_> {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, String> {
        if let Some(call) = OtherToolsCall::parse(method, &args) {
            return (self.call_other_tools)(call?);
        }
        let call = Call::parse(method, &with_defaults(method, args))?;
        let Call::Host(create_operation @ HostCall::CreateOperation { .. }) = call else {
            return (self.read)(call);
        };
        if let HostCall::CreateOperation { options, .. } = &create_operation
            && !options.blobs.is_empty()
        {
            return Err("an operation written for another tool can't name blobs".into());
        }
        let mut create_operations = self.create_operations.borrow_mut();
        if create_operations.len() == MAX_OPERATIONS {
            return Err(format!("it may write {MAX_OPERATIONS} operations at once"));
        }
        create_operations.push(create_operation);
        Ok(Value::Null)
    }
}

/// What a page can leave out, which `toolkit/api.js` fills in for it.
fn with_defaults(method: &str, mut args: Vec<Value>) -> Vec<Value> {
    match (method, args.len()) {
        ("topic", 1) => args.push(json!("")),
        ("createOperation", 3) => args.push(json!({})),
        _ => {}
    }
    args
}

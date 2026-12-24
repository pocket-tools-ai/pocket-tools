//! Running the code that answers what another tool asks, over whatever holds
//! this one's data: see `docs/connections.md`.

use std::cell::RefCell;

use serde_json::{Value, json};
use tool::{
    TopicId,
    mcp::{Answer, ContextMethods, RunError},
};

use crate::{Call, HostCall};

/// More than the code of any tool should write at once.
const MAX_OPERATIONS: usize = 100;

/// An operation the code asks for. Whoever runs it publishes all of them or
/// none.
#[derive(Clone, Debug, PartialEq)]
pub struct ProposedOperation {
    pub topic_id: TopicId,
    pub op_type: String,
    pub payload: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    pub output: Value,
    pub proposed: Vec<ProposedOperation>,
}

/// Runs the code on `input`. What it reads is answered by `read`; what it
/// writes is only kept, for whoever runs it to publish.
pub fn run_answer(
    answer: &Answer,
    input: &Value,
    read: &dyn Fn(Call) -> Result<Value, String>,
) -> Result<Ran, RunError> {
    let running = Running {
        read,
        proposed: RefCell::default(),
    };
    let output = answer.run(input, &running)?;
    Ok(Ran {
        output,
        proposed: running.proposed.into_inner(),
    })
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

struct Running<'a> {
    read: &'a dyn Fn(Call) -> Result<Value, String>,
    proposed: RefCell<Vec<ProposedOperation>>,
}

impl ContextMethods for Running<'_> {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, String> {
        match Call::parse(method, &with_defaults(method, args))? {
            Call::Host(HostCall::CreateOperation {
                topic_id,
                op_type,
                payload,
                options,
            }) => {
                if !options.blobs.is_empty() {
                    return Err("an operation written for another tool can't name blobs".into());
                }
                let mut proposed = self.proposed.borrow_mut();
                if proposed.len() == MAX_OPERATIONS {
                    return Err(format!("it may write {MAX_OPERATIONS} operations at once"));
                }
                proposed.push(ProposedOperation {
                    topic_id,
                    op_type,
                    payload,
                });
                Ok(Value::Null)
            }
            call => (self.read)(call),
        }
    }
}

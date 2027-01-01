//! What a tool's own page reads and writes through: see
//! `docs/queries-and-mutations.md`.

mod read_by_query;

pub use read_by_query::ReadByQuery;

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    time::Instant,
};

use serde::Serialize;
use serde_json::Value;

use crate::{
    SandboxError, ToolTexts,
    api::{ApiCall, NodeCall},
    sandbox::{Limits, Script},
};

/// Unlike a rule's, these can change: only one device runs the code.
const STEPS: u64 = 2_000;
const MEMORY_BYTES: usize = 64 * 1024 * 1024;

/// All the app waits while they are published.
const MAX_OPERATIONS: usize = 1_000;

const TRANSLATE: &str = "translate";
const METHODS_OF_A_QUERY: [&str; 9] = [
    TRANSLATE,
    "me",
    "topic",
    "listTopics",
    "allLogsForTopic",
    "getLog",
    "getLogByTimestamp",
    "getMembers",
    "readBlob",
];
const METHODS_ONLY_OF_A_MUTATION: [&str; 7] = [
    CREATE_OPERATION,
    STORE_BLOB,
    "createSpace",
    "joinSpace",
    "myKeyBundle",
    "addMember",
    "removeMember",
];
const CREATE_OPERATION: &str = "createOperation";
/// Not the page's, which gives bytes: here it is given one of the input's files.
const STORE_BLOB: &str = "storeBlob";

#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    pub(crate) script: Script,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mutation {
    pub(crate) script: Script,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct QueryAnswer {
    pub output: Value,
    pub reads: BTreeSet<ReadByQuery>,
}

/// What a mutation's code calls.
#[derive(Clone, Debug, PartialEq)]
pub enum CallOfMutation {
    ToNode(NodeCall),
    StoreBlob(StoreInputFile),
}

/// One of the files of the input, by its place among them.
#[derive(Clone, Debug, PartialEq)]
pub struct StoreInputFile {
    pub file: usize,
    pub topic: Option<crate::TopicId>,
}

impl StoreInputFile {
    fn read(args: &[Value]) -> Result<Self, String> {
        let file = args.first().and_then(|file| file.get("$file")?.as_u64());
        let Some(file) = file else {
            return Err("storeBlob[0]: it is not one of the files in the input".to_string());
        };
        let options = args.get(1).cloned().unwrap_or_default();
        let options: Option<crate::api::StoreBlobOptions> =
            serde_json::from_value(options).map_err(|error| format!("storeBlob[1]: {error}"))?;
        Ok(StoreInputFile {
            file: file as usize,
            topic: options.unwrap_or_default().topic,
        })
    }
}

impl Query {
    pub fn execute(
        &self,
        input: &Value,
        node: &dyn Fn(NodeCall) -> Result<Value, String>,
        texts: &ToolTexts,
        deadline: Instant,
    ) -> Result<QueryAnswer, SandboxError> {
        let reads = RefCell::new(BTreeSet::new());
        let answer = |method: &str, args: Vec<Value>| {
            let call = node_call(method, &args)?;
            // Noted before it is read: what changes in between is then seen.
            reads.borrow_mut().extend(ReadByQuery::of_call(&call));
            node(call)
        };
        let methods = &METHODS_OF_A_QUERY;
        let output = run(
            &self.script,
            "query",
            input,
            methods,
            &answer,
            texts,
            deadline,
        )?;
        Ok(QueryAnswer {
            output,
            reads: reads.into_inner(),
        })
    }
}

impl Mutation {
    pub fn execute(
        &self,
        input: &Value,
        answer_call: &dyn Fn(CallOfMutation) -> Result<Value, String>,
        texts: &ToolTexts,
        deadline: Instant,
    ) -> Result<Value, SandboxError> {
        let created = Cell::new(0);
        let answer = |method: &str, args: Vec<Value>| {
            if method == CREATE_OPERATION {
                if created.get() == MAX_OPERATIONS {
                    return Err(format!("it may write {MAX_OPERATIONS} operations at once"));
                }
                created.set(created.get() + 1);
            }
            answer_call(if method == STORE_BLOB {
                CallOfMutation::StoreBlob(StoreInputFile::read(&args)?)
            } else {
                CallOfMutation::ToNode(node_call(method, &args)?)
            })
        };
        let methods = [&METHODS_OF_A_QUERY[..], &METHODS_ONLY_OF_A_MUTATION].concat();
        run(
            &self.script,
            "mutate",
            input,
            &methods,
            &answer,
            texts,
            deadline,
        )
    }
}

fn node_call(method: &str, args: &[Value]) -> Result<NodeCall, String> {
    match ApiCall::parse(method, args)? {
        ApiCall::ToNode(call) => Ok(call),
        _ => Err(format!("{method} is only for the tool's page")),
    }
}

fn run(
    script: &Script,
    function: &str,
    input: &Value,
    methods: &[&'static str],
    answer: &dyn Fn(&str, Vec<Value>) -> Result<Value, String>,
    texts: &ToolTexts,
    deadline: Instant,
) -> Result<Value, SandboxError> {
    let answer = |method: &str, args: Vec<Value>| {
        // The sandbox looks at the clock only once in a while.
        if deadline <= Instant::now() {
            return Err(SandboxError::OutOfTime.to_string());
        }
        if method == TRANSLATE {
            return texts.answer_translate(&args);
        }
        answer(method, args)
    };
    let limits = Limits {
        steps: STEPS,
        memory_bytes: MEMORY_BYTES,
        deadline: Some(deadline),
    };
    script.call_with_methods(function, input, methods, &answer, limits)
}

#[cfg(test)]
mod tests;

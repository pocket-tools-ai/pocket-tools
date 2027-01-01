//! What a tool's page reads and writes through, and what other tools call: see
//! `docs/queries-and-mutations.md` and `docs/bridged-calls.md`.

mod definition;
mod operations_in_order;
mod read_by_query;

pub use definition::Definition;
pub(crate) use definition::DefinitionOf;
pub use read_by_query::ReadByQuery;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap},
    time::Instant,
};

use serde::Deserialize;
use serde_json::Value;

use crate::{
    DefinitionHash, Name, SandboxError, SchemaMismatch, ToolTexts, TopicId,
    api::{ApiCall, CallToOtherTools, InputFile, NodeCall, OwnCodeCall},
    sandbox::{Limits, Script},
};

/// Unlike a rule's, these can change: only one device runs the code.
const STEPS: u64 = 2_000;
const MEMORY_BYTES: usize = 64 * 1024 * 1024;

/// All the app waits while they are published.
const MAX_OPERATIONS: usize = 1_000;

const TRANSLATE: &str = "translate";
const QUERY: &str = "query";
const OPERATIONS_IN_ORDER: &str = "operationsInOrder";
const METHODS_OF_A_QUERY: [&str; 13] = [
    TRANSLATE,
    QUERY,
    OPERATIONS_IN_ORDER,
    "me",
    "topic",
    "listTopics",
    "allLogsForTopic",
    "getLog",
    "getLogByTimestamp",
    "getMembers",
    "readBlob",
    "queryTool",
    "queryTools",
];
const METHODS_ONLY_OF_A_MUTATION: [&str; 8] = [
    CREATE_OPERATION,
    STORE_BLOB,
    "createGroup",
    "joinGroup",
    "myKeyBundle",
    "addMember",
    "removeMember",
    "mutateTool",
];
const METHODS_OF_OTHER_TOOLS: [&str; 3] = ["queryTool", "queryTools", "mutateTool"];
const CREATE_OPERATION: &str = "createOperation";
/// Not the page's, which gives bytes: here it can be one of the input's files.
const STORE_BLOB: &str = "storeBlob";

#[derive(Clone, Debug, PartialEq)]
pub struct Query(pub(crate) Code);

#[derive(Clone, Debug, PartialEq)]
pub struct Mutation(pub(crate) Code);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Code {
    pub(crate) definition: Definition,
    /// Whether other tools can call it.
    pub(crate) is_exported: bool,
    /// What it calls in other tools, by the names it calls them by.
    pub(crate) external_queries: BTreeMap<Name, Definition>,
    /// Always empty for a query.
    pub(crate) external_mutations: BTreeMap<Name, Definition>,
    pub(crate) script: Script,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum CodeError {
    #[error("the input does not fit its schema: {0}")]
    Input(SchemaMismatch),
    #[error("the tool's code {0}")]
    Code(#[from] SandboxError),
    #[error("the output does not fit its schema: {0}")]
    Output(SchemaMismatch),
    #[error("a call it made to other tools stopped it")]
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OtherToolsError {
    /// Thrown in the code, which can catch it.
    Failed(String),
    /// Ends the code even if it catches it: all of it runs again later.
    Stop,
}

/// Given the definition of what is called.
pub type OtherTools<'a> =
    dyn Fn(CallToOtherTools, &Definition) -> Result<Value, OtherToolsError> + Sync + 'a;

/// What it runs with, besides its own tool's data.
#[derive(Clone, Copy)]
pub struct Surroundings<'a> {
    /// Those of its own tool, which it can call.
    pub own_queries: &'a BTreeMap<Name, Query>,
    pub other_tools: &'a OtherTools<'a>,
    pub texts: &'a ToolTexts,
    pub deadline: Instant,
}

/// Of queries of the tool inside others. It ends those that go round in a circle.
const MAX_QUERIES_DEEP: usize = 8;

/// One run of what was asked, with all the queries of the tool it calls.
struct Run<'a> {
    surroundings: Surroundings<'a>,
    /// What each gave, by its name and its input: nothing changes what it reads
    /// until something is written.
    given_by_own_queries: RefCell<HashMap<(String, String), Value>>,
    /// A call to other tools ended it all.
    is_stopped: Cell<bool>,
}

impl<'a> Run<'a> {
    fn with(surroundings: Surroundings<'a>) -> Self {
        Run {
            surroundings,
            given_by_own_queries: RefCell::default(),
            is_stopped: Cell::new(false),
        }
    }
}

/// Answers what reads or writes the tool's own data.
type OwnData<'a> = dyn Fn(&str, Vec<Value>) -> Result<Value, String> + 'a;

/// What a mutation's code calls.
#[derive(Clone, Debug, PartialEq)]
pub enum CallOfMutation {
    ToNode(NodeCall),
    StoreBlob(BlobToStore),
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlobToStore {
    pub bytes: BytesOfBlob,
    pub topic: Option<TopicId>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BytesOfBlob {
    /// One of the files of the input, by its place among them.
    InputFile(usize),
    /// As another tool gives them.
    Given(InputFile),
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct StoreBlobInMutationOptions {
    topic: Option<TopicId>,
    mime: Option<String>,
}

impl BlobToStore {
    fn read(args: &[Value]) -> Result<Self, String> {
        let options = args.get(1).cloned().unwrap_or_default();
        let options: Option<StoreBlobInMutationOptions> =
            serde_json::from_value(options).map_err(|error| format!("storeBlob[1]: {error}"))?;
        let options = options.unwrap_or_default();
        let bytes = args.first().cloned().unwrap_or_default();
        let bytes = if let Some(place) = file_in_input(&bytes) {
            BytesOfBlob::InputFile(place)
        } else if bytes.is_string() {
            BytesOfBlob::Given(InputFile {
                bytes: serde_json::from_value(bytes)
                    .map_err(|error| format!("storeBlob[0]: {error}"))?,
                mime: options.mime.unwrap_or_default(),
            })
        } else {
            return Err("storeBlob[0]: it is neither a file of the input nor base64".to_string());
        };
        Ok(BlobToStore {
            bytes,
            topic: options.topic,
        })
    }
}

fn file_in_input(value: &Value) -> Option<usize> {
    value.get("$file")?.as_u64().map(|place| place as usize)
}

/// By their place among those the page gave. Code has only the ones its own
/// input names: whoever called it may have more.
pub fn files_named_in(input: &Value) -> BTreeSet<usize> {
    if let Some(place) = file_in_input(input) {
        return BTreeSet::from([place]);
    }
    match input {
        Value::Array(items) => items.iter().flat_map(files_named_in).collect(),
        Value::Object(fields) => fields.values().flat_map(files_named_in).collect(),
        _ => BTreeSet::new(),
    }
}

impl Query {
    pub fn definition(&self) -> &Definition {
        &self.0.definition
    }

    pub fn is_exported(&self) -> bool {
        self.0.is_exported
    }

    /// Tells `note` what it reads, before it is read: what changes in between
    /// is then seen.
    pub fn execute(
        &self,
        input: &Value,
        node: &dyn Fn(NodeCall) -> Result<Value, String>,
        note: &dyn Fn(ReadByQuery),
        surroundings: Surroundings,
    ) -> Result<Value, CodeError> {
        let answer = |method: &str, args: Vec<Value>| {
            let call = node_call(method, &args)?;
            if let Some(read) = ReadByQuery::of_call(&call) {
                note(read);
            }
            node(call)
        };
        self.execute_in(&Run::with(surroundings), input, &answer, 0)
    }

    fn execute_in(
        &self,
        run: &Run,
        input: &Value,
        own_data: &OwnData,
        depth: usize,
    ) -> Result<Value, CodeError> {
        let methods = &METHODS_OF_A_QUERY;
        self.0
            .execute(run, "query", methods, input, own_data, depth)
    }
}

impl Mutation {
    pub fn definition(&self) -> &Definition {
        &self.0.definition
    }

    pub fn is_exported(&self) -> bool {
        self.0.is_exported
    }

    pub fn execute(
        &self,
        input: &Value,
        answer_call: &dyn Fn(CallOfMutation) -> Result<Value, String>,
        surroundings: Surroundings,
    ) -> Result<Value, CodeError> {
        let created = Cell::new(0);
        let answer = |method: &str, args: Vec<Value>| {
            if method == CREATE_OPERATION {
                if created.get() == MAX_OPERATIONS {
                    return Err(format!("it may write {MAX_OPERATIONS} operations at once"));
                }
                created.set(created.get() + 1);
            }
            answer_call(if method == STORE_BLOB {
                CallOfMutation::StoreBlob(BlobToStore::read(&args)?)
            } else {
                CallOfMutation::ToNode(node_call(method, &args)?)
            })
        };
        let methods = [&METHODS_OF_A_QUERY[..], &METHODS_ONLY_OF_A_MUTATION].concat();
        let run = Run::with(surroundings);
        self.0.execute(&run, "mutate", &methods, input, &answer, 0)
    }
}

fn node_call(method: &str, args: &[Value]) -> Result<NodeCall, String> {
    match ApiCall::parse(method, args)? {
        ApiCall::ToNode(call) => Ok(call),
        _ => Err(format!("{method} is only for the tool's page")),
    }
}

impl Code {
    /// Whether other tools know it by that.
    pub(crate) fn is_exported_as(&self, hash: &DefinitionHash) -> bool {
        self.is_exported && self.definition.hash == *hash
    }

    fn external_definition(&self, call: &CallToOtherTools) -> Result<&Definition, String> {
        let (definitions, folder, name) = match call {
            CallToOtherTools::QueryTool { name, .. }
            | CallToOtherTools::QueryTools { name, .. } => {
                (&self.external_queries, "external-queries", name)
            }
            CallToOtherTools::MutateTool { name, .. } => {
                (&self.external_mutations, "external-mutations", name)
            }
        };
        definitions
            .get(name.as_str())
            .ok_or_else(|| format!("there is no {folder}/{name}.json beside this code"))
    }

    /// Its script exports `function`.
    fn execute(
        &self,
        run: &Run,
        function: &str,
        methods: &[&'static str],
        input: &Value,
        own_data: &OwnData,
        depth: usize,
    ) -> Result<Value, CodeError> {
        self.definition
            .input
            .check(input)
            .map_err(CodeError::Input)?;
        let deadline = run.surroundings.deadline;
        let answer = |method: &str, args: Vec<Value>| {
            if run.is_stopped.get() {
                return Err("stopped".into());
            }
            // The sandbox looks at the clock only once in a while.
            if deadline <= Instant::now() {
                return Err(SandboxError::OutOfTime.to_string());
            }
            if !METHODS_OF_A_QUERY.contains(&method) {
                run.given_by_own_queries.borrow_mut().clear();
            }
            match method {
                TRANSLATE => run.surroundings.texts.answer_translate(&args),
                QUERY => call_own_query(run, &args, own_data, depth + 1),
                OPERATIONS_IN_ORDER => operations_in_order::read(&args, own_data),
                _ if METHODS_OF_OTHER_TOOLS.contains(&method) => {
                    self.call_other_tools(run, method, &args)
                }
                _ => own_data(method, args),
            }
        };
        let limits = Limits {
            steps: STEPS,
            memory_bytes: MEMORY_BYTES,
            deadline: Some(deadline),
        };
        let returned = self
            .script
            .call_with_methods(function, input, methods, &answer, limits);
        if run.is_stopped.get() {
            return Err(CodeError::Stopped);
        }
        let output = returned?;
        let output_schema = &self.definition.output;
        let checked = output_schema.check_without_revealing_values(&output);
        checked.map_err(CodeError::Output)?;
        Ok(output)
    }

    fn call_other_tools(&self, run: &Run, method: &str, args: &[Value]) -> Result<Value, String> {
        let ApiCall::ToOtherTools(call) = ApiCall::parse(method, args)? else {
            return Err(format!("{method} is not a call to other tools"));
        };
        let definition = self.external_definition(&call)?;
        (run.surroundings.other_tools)(call, definition).map_err(|error| match error {
            OtherToolsError::Failed(why) => why,
            OtherToolsError::Stop => {
                run.is_stopped.set(true);
                "stopped".to_string()
            }
        })
    }
}

/// It reads what whoever calls it does, what a mutation has just written too.
fn call_own_query(
    run: &Run,
    args: &[Value],
    own_data: &OwnData,
    depth: usize,
) -> Result<Value, String> {
    let ApiCall::ToOwnCode(OwnCodeCall::Query { name, input, .. }) = ApiCall::parse(QUERY, args)?
    else {
        return Err("it is not a call to a query".to_string());
    };
    let query = run.surroundings.own_queries.get(name.as_str());
    let query = query.ok_or_else(|| format!("this tool has no queries/{name}/"))?;
    if depth > MAX_QUERIES_DEEP {
        return Err(format!("too many queries call each other, {name} the last"));
    }
    let asked = (name, input.to_string());
    if let Some(given) = run.given_by_own_queries.borrow().get(&asked) {
        return Ok(given.clone());
    }
    let given = query
        .execute_in(run, &input, own_data, depth)
        .map_err(|error| format!("queries/{}: {error}", asked.0))?;
    run.given_by_own_queries
        .borrow_mut()
        .insert(asked, given.clone());
    Ok(given)
}

#[cfg(test)]
mod tests;

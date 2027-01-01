//! What a tool's page reads and writes through, and what other tools call: see
//! `docs/queries-and-mutations.md` and `docs/bridged-calls.md`.

mod definition;
mod read_by_query;

pub use definition::Definition;
pub use read_by_query::ReadByQuery;

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

use serde::Deserialize;
use serde_json::Value;

use crate::{
    DefinitionHash, Name, SandboxError, SchemaMismatch, ToolTexts, TopicId,
    api::{ApiCall, CallToOtherTools, InputFile, NodeCall},
    sandbox::{Limits, Script},
};

/// Unlike a rule's, these can change: only one device runs the code.
const STEPS: u64 = 2_000;
const MEMORY_BYTES: usize = 64 * 1024 * 1024;

/// All the app waits while they are published.
const MAX_OPERATIONS: usize = 1_000;

const TRANSLATE: &str = "translate";
const METHODS_OF_A_QUERY: [&str; 11] = [
    TRANSLATE,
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
    "createSpace",
    "joinSpace",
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
    /// Without one it is only for the tool's own page.
    pub(crate) definition: Option<Definition>,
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
    pub other_tools: &'a OtherTools<'a>,
    pub texts: &'a ToolTexts,
    pub deadline: Instant,
}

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
    pub fn definition(&self) -> Option<&Definition> {
        self.0.definition.as_ref()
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
        let methods = &METHODS_OF_A_QUERY;
        self.0.run("query", methods, input, &answer, surroundings)
    }
}

impl Mutation {
    pub fn definition(&self) -> Option<&Definition> {
        self.0.definition.as_ref()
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
        self.0.run("mutate", &methods, input, &answer, surroundings)
    }
}

fn node_call(method: &str, args: &[Value]) -> Result<NodeCall, String> {
    match ApiCall::parse(method, args)? {
        ApiCall::ToNode(call) => Ok(call),
        _ => Err(format!("{method} is only for the tool's page")),
    }
}

impl Code {
    pub(crate) fn is_known_by(&self, hash: &DefinitionHash) -> bool {
        let definition = self.definition.as_ref();
        definition.is_some_and(|definition| definition.hash == *hash)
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
    fn run(
        &self,
        function: &str,
        methods: &[&'static str],
        input: &Value,
        answer: &dyn Fn(&str, Vec<Value>) -> Result<Value, String>,
        Surroundings {
            other_tools,
            texts,
            deadline,
        }: Surroundings,
    ) -> Result<Value, CodeError> {
        if let Some(definition) = &self.definition {
            definition.input.check(input).map_err(CodeError::Input)?;
        }
        let is_stopped = Cell::new(false);
        let answer = |method: &str, args: Vec<Value>| {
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
            if !METHODS_OF_OTHER_TOOLS.contains(&method) {
                return answer(method, args);
            }
            let ApiCall::ToOtherTools(call) = ApiCall::parse(method, &args)? else {
                return Err(format!("{method} is not a call to other tools"));
            };
            let definition = self.external_definition(&call)?;
            other_tools(call, definition).map_err(|error| match error {
                OtherToolsError::Failed(why) => why,
                OtherToolsError::Stop => {
                    is_stopped.set(true);
                    "stopped".to_string()
                }
            })
        };
        let limits = Limits {
            steps: STEPS,
            memory_bytes: MEMORY_BYTES,
            deadline: Some(deadline),
        };
        let returned = self
            .script
            .call_with_methods(function, input, methods, &answer, limits);
        if is_stopped.get() {
            return Err(CodeError::Stopped);
        }
        let output = returned?;
        if let Some(definition) = &self.definition {
            let checked = definition.output.check_without_revealing_values(&output);
            checked.map_err(CodeError::Output)?;
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests;

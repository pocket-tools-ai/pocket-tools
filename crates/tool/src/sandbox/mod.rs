mod quickjs;
#[cfg(test)]
mod tests;

use std::{fmt, sync::Arc, time::Instant};

use serde_json::{Map, Value};

use crate::{OpHash, WrittenOp};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Counted in the engine's interrupt checks, not single instructions:
    /// QuickJS makes one every ten thousand loop turns or function calls.
    pub steps: u64,
    pub memory_bytes: usize,
    /// Never for a rule, whose verdict can't depend on the clock.
    pub deadline: Option<Instant>,
}

/// Every peer must reach the same verdict on the same operation, so these are
/// part of the protocol: changing them splits old and new app versions.
/// A notification runs within the same.
pub(crate) const VALIDATE_LIMITS: Limits = Limits {
    steps: 2_000,
    memory_bytes: 32 * 1024 * 1024,
    deadline: None,
};

// Part of the protocol, as the limits are: a rule that asks `ctx.getLog`
// for more throws on every device.
pub const MAX_LOG_OPS: u32 = 1_000;

// Only whether the file loads and exports its function: what it does with
// real operations can't be known before it judges them.
const EXPORT_CHECK_LIMITS: Limits = Limits {
    steps: 100,
    memory_bytes: 16 * 1024 * 1024,
    deadline: None,
};

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum SandboxError {
    #[error("is not valid JavaScript: {0}")]
    InvalidSource(String),
    #[error("ran out of steps")]
    OutOfSteps,
    #[error("took too long")]
    OutOfTime,
    #[error("ran out of memory")]
    OutOfMemory,
    #[error("threw: {0}")]
    Threw(String),
    #[error("does not export a function called {0}")]
    NotExported(String),
    #[error("is async or returned a promise: {0} must return its answer synchronously")]
    Async(String),
}

/// What `ctx.get` and `ctx.getLog` answer inside a tool's rules: always a
/// valid operation of the topic. Anything else stops the rule, which never
/// sees it. What a rule asks for that is not the hash of an operation never
/// gets here: the sandbox refuses it itself.
pub trait OperationLookup {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError>;
    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, LookupError>;
}

// Every device must reach the same verdict, and one that lacks an operation,
// or has not judged it yet, can't tell what the others answer for it: the
// rule stops there, and its verdict waits until that operation has its own.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("it names operation {0}, which this device does not have")]
pub struct MissingOp(pub OpHash);

// As in Holochain, what an operation depends on being invalid makes it
// invalid: a rule never has to handle a reference to nothing.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum InvalidReference {
    #[error("it names operation {0}, which was refused")]
    NamesRejectedOp(OpHash),
    #[error("it names operation {0}, written under later rules than its own")]
    NamesOpUnderLaterRules(OpHash),
    #[error("it names {0:?}, which is not an operation's hash")]
    NamesNoOp(String),
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum LookupError {
    #[error(transparent)]
    Missing(#[from] MissingOp),
    #[error(transparent)]
    Invalid(#[from] InvalidReference),
}

/// What answers a method the code calls, with its arguments.
pub(crate) type AnswerMethod<'a> = dyn Fn(&str, Vec<Value>) -> Result<Value, String> + 'a;

/// A topic with nothing in it to look up: whatever a rule names, it waits
/// for.
pub struct EmptyTopic;

impl OperationLookup for EmptyTopic {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError> {
        Err(MissingOp(*hash).into())
    }

    fn get_log(&self, hash: &OpHash, _max_ops: usize) -> Result<Vec<WrittenOp>, LookupError> {
        Err(MissingOp(*hash).into())
    }
}

/// Code of the tool that runs here, such as a `validate.js` or the
/// `index.js` of a function, parsed once into bytecode that every call runs
/// in a fresh, limited runtime.
#[derive(Clone)]
pub struct Script {
    source: String,
    bytecode: Arc<Vec<u8>>,
}

impl Script {
    /// The script, once it is known to load and export `function`.
    pub(crate) fn compile(source: String, function: &str) -> Result<Self, SandboxError> {
        let bytecode = quickjs::compile(&source)?;
        quickjs::exports(&bytecode, function, EXPORT_CHECK_LIMITS)?;
        Ok(Script {
            source,
            bytecode: Arc::new(bytecode),
        })
    }

    /// Calls `function(args, ctx)`, where `ctx` holds `ctx_values` plus
    /// `ctx.get` and `ctx.getLog`, answered by `context`. It stops at the
    /// first lookup `context` does not answer with an operation: what the
    /// rule would ask next may depend on the answer.
    pub(crate) fn call(
        &self,
        function: &str,
        args: &Value,
        ctx_values: &Map<String, Value>,
        context: &dyn OperationLookup,
        limits: Limits,
    ) -> Result<Result<Value, SandboxError>, LookupError> {
        quickjs::call(&self.bytecode, function, args, ctx_values, context, limits)
    }

    /// Calls `function(args, ctx)`, where `ctx` has these methods, answered
    /// by `answer`: what it refuses is thrown in the code.
    pub(crate) fn call_with_methods(
        &self,
        function: &str,
        args: &Value,
        methods: &[&'static str],
        answer: &AnswerMethod,
        limits: Limits,
    ) -> Result<Value, SandboxError> {
        quickjs::call_with_methods(&self.bytecode, function, args, methods, answer, limits)
    }
}

impl PartialEq for Script {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
    }
}

impl fmt::Debug for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Script").field(&self.source).finish()
    }
}

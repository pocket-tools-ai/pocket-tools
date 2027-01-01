mod quickjs;
#[cfg(test)]
mod tests;

use std::{fmt, sync::Arc, time::Instant};

use serde_json::{Map, Value};

use crate::{OpHash, WrittenOp};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// QuickJS's interrupt checks: one every ten thousand loop turns or calls.
    pub steps: u64,
    pub memory_bytes: usize,
    /// Never for a rule, whose verdict can't depend on the clock.
    pub deadline: Option<Instant>,
}

/// Part of the protocol: changing them splits old and new app versions.
pub(crate) const VALIDATE_LIMITS: Limits = Limits {
    steps: 2_000,
    memory_bytes: 32 * 1024 * 1024,
    deadline: None,
};

// Part of the protocol, as the limits are.
pub const MAX_LOG_OPS: u32 = 1_000;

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

/// An error stops the rule, which never sees it.
pub trait OperationLookup {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError>;
    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, LookupError>;
}

// The verdict waits for it: this device can't tell what those that have it
// answer.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("it names operation {0}, which this device does not have")]
pub struct MissingOp(pub OpHash);

// As in Holochain, what depends on an invalid operation is invalid.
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

pub(crate) type AnswerMethod<'a> = dyn Fn(&str, Vec<Value>) -> Result<Value, String> + 'a;

/// What code about one operation is given beside it.
#[derive(Clone, Copy)]
struct CtxOfOperation<'a> {
    values: &'a Map<String, Value>,
    operations: &'a dyn OperationLookup,
    translate: Option<&'a AnswerMethod<'a>>,
}

pub struct EmptyTopic;

impl OperationLookup for EmptyTopic {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError> {
        Err(MissingOp(*hash).into())
    }

    fn get_log(&self, hash: &OpHash, _max_ops: usize) -> Result<Vec<WrittenOp>, LookupError> {
        Err(MissingOp(*hash).into())
    }
}

#[derive(Clone)]
pub struct Script {
    source: String,
    bytecode: Arc<Vec<u8>>,
}

impl Script {
    pub(crate) fn compile(source: String, function: &str) -> Result<Self, SandboxError> {
        let bytecode = quickjs::compile(&source)?;
        quickjs::check_exports_function(&bytecode, function, EXPORT_CHECK_LIMITS)?;
        Ok(Script {
            source,
            bytecode: Arc::new(bytecode),
        })
    }

    /// Stops at the first lookup that gives no operation: what the rule would
    /// ask next may depend on it.
    pub(crate) fn call(
        &self,
        function: &str,
        args: &Value,
        ctx_values: &Map<String, Value>,
        context: &dyn OperationLookup,
        limits: Limits,
    ) -> Result<Result<Value, SandboxError>, LookupError> {
        let ctx = CtxOfOperation {
            values: ctx_values,
            operations: context,
            translate: None,
        };
        quickjs::call(&self.bytecode, function, args, ctx, limits)
    }

    /// As `call`, with a `ctx.translate` that `translate` answers. Never for a
    /// rule, whose verdict can't depend on what the person reads.
    pub(crate) fn call_with_translate(
        &self,
        function: &str,
        args: &Value,
        ctx_values: &Map<String, Value>,
        context: &dyn OperationLookup,
        translate: &AnswerMethod,
        limits: Limits,
    ) -> Result<Result<Value, SandboxError>, LookupError> {
        let ctx = CtxOfOperation {
            values: ctx_values,
            operations: context,
            translate: Some(translate),
        };
        quickjs::call(&self.bytecode, function, args, ctx, limits)
    }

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

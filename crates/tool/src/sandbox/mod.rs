mod quickjs;
#[cfg(test)]
mod tests;

use std::{fmt, sync::Arc};

use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Counted in engine interrupt checks, not single instructions: one step
    /// is a few thousand loop iterations or function calls.
    pub steps: u64,
    pub memory_bytes: usize,
}

/// Every peer must reach the same verdict on the same operation, so these are
/// part of the protocol: changing them splits old and new app versions.
pub const VALIDATE_LIMITS: Limits = Limits {
    steps: 2_000,
    memory_bytes: 32 * 1024 * 1024,
};

pub(crate) const NOTIFY_LIMITS: Limits = Limits {
    steps: 2_000,
    memory_bytes: 32 * 1024 * 1024,
};

// Only whether the file loads and exports its function: what it does with
// real operations can't be known before it judges them.
const EXPORT_CHECK_LIMITS: Limits = Limits {
    steps: 100,
    memory_bytes: 16 * 1024 * 1024,
};

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum SandboxError {
    #[error("is not valid JavaScript: {0}")]
    InvalidSource(String),
    #[error("ran out of steps")]
    OutOfSteps,
    #[error("ran out of memory")]
    OutOfMemory,
    #[error("threw: {0}")]
    Threw(String),
    #[error("does not export a function called {0}")]
    NotExported(String),
}

/// What `ctx.get` and `ctx.getLog` answer inside a tool's rules: the other
/// operations of the topic they may look at.
pub trait TopicContext {
    fn get(&self, hash: &str) -> Option<Value>;
    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value>;
    /// The key of the topic being judged, as `ctx.topicKey`: empty for the one
    /// topic of its type a tool shares, unknown outside a node.
    fn topic_key(&self) -> Option<String> {
        None
    }
}

/// A topic with nothing in it to look up.
pub struct NoContext;

impl TopicContext for NoContext {
    fn get(&self, _hash: &str) -> Option<Value> {
        None
    }

    fn get_log(&self, _hash: &str, _max_ops: usize) -> Vec<Value> {
        Vec::new()
    }
}

/// A `validate.js` or `notify.js`, parsed once into bytecode that every call
/// runs in a fresh, limited runtime.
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

    pub fn source(&self) -> &str {
        &self.source
    }

    /// Calls `function(args, ctx)`, where `ctx` holds `ctx_values` plus
    /// `ctx.get` and `ctx.getLog`, answered by `context`.
    pub(crate) fn call(
        &self,
        function: &str,
        args: &Value,
        ctx_values: &Map<String, Value>,
        context: &dyn TopicContext,
        limits: Limits,
    ) -> Result<Value, SandboxError> {
        quickjs::call(&self.bytecode, function, args, ctx_values, context, limits)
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

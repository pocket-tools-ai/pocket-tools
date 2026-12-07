mod quickjs;

pub use quickjs::QuickJsSandbox;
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

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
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

/// What a sandboxed function may look up besides its own arguments.
pub trait HostLookups {
    fn get(&self, hash: &str) -> Option<Value>;
    fn get_log(&self, hash: &str, max_ops: usize) -> Vec<Value>;
}

pub struct NoLookups;

impl HostLookups for NoLookups {
    fn get(&self, _hash: &str) -> Option<Value> {
        None
    }

    fn get_log(&self, _hash: &str, _max_ops: usize) -> Vec<Value> {
        Vec::new()
    }
}

pub trait Sandbox {
    /// Calls `function(args, ctx)` of the JavaScript module `source`, where
    /// `ctx` holds `ctx_values` plus `ctx.get` and `ctx.getLog`, which are
    /// answered by `host`.
    fn call(
        &self,
        source: &str,
        function: &str,
        args: &Value,
        ctx_values: &Map<String, Value>,
        host: &dyn HostLookups,
        limits: Limits,
    ) -> Result<Value, SandboxError>;

    /// Whether the module `source` loads and exports `function`, without
    /// calling it: what a tool must offer before it can judge anything.
    fn exports(&self, source: &str, function: &str, limits: Limits) -> Result<(), SandboxError>;
}

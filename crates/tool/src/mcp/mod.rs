//! What tools ask each other, written as MCP tools are: a tool exposes
//! definitions, with the code that answers them, and consumes those of
//! others. See `docs/bridged-calls.md`.

mod definition;
mod execute_call;

pub use definition::Definition;
pub use execute_call::{CallError, execute_call};

use crate::sandbox::Script;

/// A definition other tools can call, and the code that answers.
#[derive(Clone, Debug, PartialEq)]
pub struct ExposedDefinition {
    pub definition: Definition,
    pub(crate) script: Script,
}

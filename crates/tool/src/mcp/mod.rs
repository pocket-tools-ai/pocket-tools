//! What tools ask each other, written as MCP tools are: a tool exposes
//! definitions, with the code that answers them, and consumes those of
//! others. See `docs/bridged-calls.md`.

mod calling;
mod definition;

pub use calling::{CallContext, CallError};
pub use definition::{Definition, Effect};

use crate::rules::sandbox::Script;

/// A definition other tools can call, and the code that answers.
#[derive(Clone, Debug, PartialEq)]
pub struct ExposedDefinition {
    pub definition: Definition,
    pub(crate) script: Script,
}

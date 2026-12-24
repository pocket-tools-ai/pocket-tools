//! What a tool can ask of the person's other tools, written as MCP tools
//! are: see `docs/connections.md`. A tool that answers has the definition
//! and the code that answers it; one that asks has the same definition.

mod definition;
mod running;

pub use definition::{Definition, Effect};
pub use running::{ContextMethods, RunError};

use crate::rules::sandbox::Script;

/// A definition this tool answers, and the code that does.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub definition: Definition,
    pub(crate) script: Script,
}

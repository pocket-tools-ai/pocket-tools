//! What tools ask each other, written as MCP tools are: a tool exposes
//! definitions, with the code that answers them, and consumes those of
//! others. See `docs/bridged-calls.md`.

mod definition;
mod execute_call;

pub use definition::Definition;
pub use execute_call::{CallError, ExecutedCall, OperationToCreate};

use crate::sandbox::Script;

/// What handles the calls to a definition the tool exposes: the code in its
/// `mcp/` folder.
#[derive(Clone, Debug, PartialEq)]
pub struct CallHandler {
    pub definition: Definition,
    pub(crate) script: Script,
}

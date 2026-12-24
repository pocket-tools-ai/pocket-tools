//! What the person's other tools can call: a tool has functions, and says
//! which external functions, of the others, it calls. Defined as MCP tools
//! are. See `docs/bridged-calls.md`.

mod definition;
mod execute_call;

pub use definition::FunctionDefinition;
pub use execute_call::{CallError, ExecutedCall, OperationToCreate, OtherToolsError};

use crate::sandbox::Script;

/// A folder in `functions/`.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolFunction {
    pub definition: FunctionDefinition,
    pub(crate) script: Script,
}

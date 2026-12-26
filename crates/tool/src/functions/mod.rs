//! What tools call on each other: see `docs/bridged-calls.md`.

mod definition;
mod execute_call;

pub use definition::FunctionDefinition;
pub use execute_call::{CallError, ExecutedCall, OperationToCreate, OtherToolsError};

use crate::sandbox::Script;

#[derive(Clone, Debug, PartialEq)]
pub struct ToolFunction {
    pub definition: FunctionDefinition,
    pub(crate) script: Script,
}

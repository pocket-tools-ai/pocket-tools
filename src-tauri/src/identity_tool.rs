//! The files the identity tool starts from: `docs/identity.md`.

use include_dir::{Dir, include_dir};
use tool::ToolBundle;
use tools_runtime::{ToolsRuntime, ToolsRuntimeError};

static IDENTITY_TOOL_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/../identity");

pub async fn create_identity_tool_once(tools: &ToolsRuntime) -> Result<(), ToolsRuntimeError> {
    let files = ToolBundle::new(tool_editor::files_in_embedded_dir(&IDENTITY_TOOL_DIR))?;
    tools.create_identity_tool_once(files).await
}

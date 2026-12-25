//! The identity tool's files, which the app carries: `docs/identity.md`.

use include_dir::{Dir, include_dir};
use tool::ToolBundle;
use tools_runtime::{ToolsRuntime, ToolsRuntimeError};

static IDENTITY_TOOL_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/../identity");

pub async fn install_or_update_identity_tool(
    tools: &ToolsRuntime,
) -> Result<(), ToolsRuntimeError> {
    let shipped = ToolBundle::new(tool_editor::files_in_embedded_dir(&IDENTITY_TOOL_DIR))?;
    tools.install_or_update_identity_tool(shipped).await
}

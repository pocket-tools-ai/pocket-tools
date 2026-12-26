//! What the shell can ask of the app. Tools never reach these: they only talk
//! to the shell, through the tool API.

pub mod bridged_calls;
pub mod editor;
mod error;
pub mod error_reports;
pub mod gateway;
pub mod identity;
pub mod microphone;
pub mod notifications;
pub mod tool_calls;
pub mod tools;
#[cfg(target_os = "linux")]
pub mod voice;

pub use error::CommandError;

use crate::changed::WithWhatChanged;
use tools_runtime::ToolsRuntime;

/// Answers with what `work` gives and what it changed of the tools: what
/// differs between before and after it. The interface hears of those as
/// the tools change, whoever changes them.
async fn run_and_report_changed_tools<T, E>(
    tools: &ToolsRuntime,
    work: impl Future<Output = Result<T, E>>,
) -> Result<WithWhatChanged<T>, CommandError>
where
    CommandError: From<E>,
{
    let before = tools.snapshot();
    let value = work.await?;
    let changed = tools.snapshot().changed_since(&before);
    let changed = changed.into_iter().map(Into::into).collect();
    Ok(WithWhatChanged { value, changed })
}

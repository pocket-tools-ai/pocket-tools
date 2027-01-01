//! Tools never reach these: they only talk to the shell, through the tool API.

pub mod bridged_calls;
pub mod editor;
mod error;
pub mod error_reports;
pub mod external_domains;
pub mod gateway;
pub mod identity;
pub mod microphone;
pub mod notifications;
pub mod outside_links;
pub mod tool_calls;
pub mod tools;

pub use error::CommandError;

use std::pin::Pin;

use crate::changed::WithWhatChanged;
use tools_runtime::ToolsRuntime;

async fn run_and_report_changed_tools<T, E>(
    tools: &ToolsRuntime,
    work: Pin<Box<impl Future<Output = Result<T, E>>>>,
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

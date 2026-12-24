//! What the shell can ask of the app. Tools never reach these: they only talk
//! to the shell, through the tool API.

pub mod bridged_calls;
pub mod data;
pub mod editor;
mod error;
pub mod gateway;
pub mod notifications;
pub mod personal;
pub mod tools;
#[cfg(target_os = "linux")]
pub mod voice;

pub use error::CommandError;

use crate::{changed::Mutated, tools::Tools};

/// Answers with what `work` gives and what it changed of the tools: what
/// differs between before and after it. The interface hears of those as
/// the tools change, whoever changes them.
async fn changing_tools<T, E>(
    tools: &Tools,
    work: impl Future<Output = Result<T, E>>,
) -> Result<Mutated<T>, CommandError>
where
    CommandError: From<E>,
{
    let before = tools.snapshot();
    let value = work.await?;
    let changed = tools.snapshot().changed_since(&before);
    Ok(Mutated { value, changed })
}

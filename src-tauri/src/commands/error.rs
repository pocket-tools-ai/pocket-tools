use std::fmt::Display;

use serde::Serialize;

use crate::{editors::EditorsError, links::NotALink, opened_files::OpenedFileError};
use tools_runtime::{SharingError, ToolsRuntimeError};

/// What a command fails with: what kind of failure, for the interface to
/// act on, and its message, which it shows.
#[derive(Debug, Serialize, specta::Type)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum CommandError {
    /// What was asked can't be done, as it is now.
    Refused(String),
    /// Something on this device or on the way to another did not work.
    Failed(String),
    /// The message is the name of another tool that would change with the
    /// draft, and that itself changed since: the person can ask for it again.
    ToolChangedSince(String),
}

fn told(kind: fn(String) -> CommandError, error: impl Display) -> CommandError {
    // Tools tend to show their own message instead of this one.
    log::error!("{error}");
    kind(error.to_string())
}

impl From<ToolsRuntimeError> for CommandError {
    fn from(error: ToolsRuntimeError) -> Self {
        let kind = match &error {
            ToolsRuntimeError::UnknownTool(_)
            | ToolsRuntimeError::NotOpen(_)
            | ToolsRuntimeError::Refused(_)
            | ToolsRuntimeError::Tool(_)
            | ToolsRuntimeError::Bundle(_) => CommandError::Refused,
            ToolsRuntimeError::NoBundle
            | ToolsRuntimeError::Io(_)
            | ToolsRuntimeError::PersonalSpace(_)
            | ToolsRuntimeError::Sharing(_)
            | ToolsRuntimeError::ToolNode(_)
            | ToolsRuntimeError::Store(_) => CommandError::Failed,
        };
        told(kind, error)
    }
}

impl From<EditorsError> for CommandError {
    fn from(error: EditorsError) -> Self {
        match error {
            EditorsError::Tools(error) => error.into(),
            EditorsError::ToolChangedSince(name) => told(CommandError::ToolChangedSince, name),
            error => told(CommandError::Refused, error),
        }
    }
}

impl From<OpenedFileError> for CommandError {
    fn from(error: OpenedFileError) -> Self {
        let kind = match &error {
            OpenedFileError::Unreadable(_) => CommandError::Failed,
            OpenedFileError::NotAToolFile(_)
            | OpenedFileError::TooLarge
            | OpenedFileError::NotATool(_) => CommandError::Refused,
        };
        told(kind, error)
    }
}

impl From<NotALink> for CommandError {
    fn from(error: NotALink) -> Self {
        told(CommandError::Refused, error)
    }
}

impl From<&str> for CommandError {
    fn from(refusal: &str) -> Self {
        told(CommandError::Refused, refusal)
    }
}

macro_rules! failed {
    ($($error:ty),* $(,)?) => {$(
        impl From<$error> for CommandError {
            fn from(error: $error) -> Self {
                told(CommandError::Failed, error)
            }
        }
    )*};
}

failed!(
    String,
    std::io::Error,
    tauri::Error,
    SharingError,
    tool_node::ToolNodeError,
);

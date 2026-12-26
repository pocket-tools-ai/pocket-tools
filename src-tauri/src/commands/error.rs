use std::fmt::Display;

use serde::Serialize;

use crate::{
    editors::EditorsError, github_repositories::RepositoryError, links::NotAToolLink,
    tool_files_of_the_system::OpenedFileError,
};
use tool_node::ToolNodeError;
use tools_runtime::{FetchSharedBundleError, ToolsRuntimeError};

/// What a command fails with: what kind of failure, for the interface to
/// act on, and its message, which it shows.
#[derive(Debug, Serialize, specta::Type)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum CommandError {
    /// What was asked can't be done, as it is now.
    Refused(String),
    /// Something did not work, and should have.
    Failed(String),
    /// The relay could not be reached or did not have what was asked of it,
    /// as when there is no connection.
    NotReached(String),
    /// The message is the name of another tool that would change with the
    /// draft, and that itself changed since: the person can ask for it again.
    ToolChangedSince(String),
}

fn log_and_convert(kind: fn(String) -> CommandError, error: impl Display) -> CommandError {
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
            | ToolsRuntimeError::Store(_) => CommandError::Failed,
            ToolsRuntimeError::Sharing(_) => CommandError::NotReached,
            ToolsRuntimeError::ToolNode(error) => kind_of(error),
        };
        log_and_convert(kind, error)
    }
}

fn kind_of(error: &ToolNodeError) -> fn(String) -> CommandError {
    match error {
        ToolNodeError::Relay(_) | ToolNodeError::NoRelay => CommandError::NotReached,
        _ => CommandError::Failed,
    }
}

impl From<ToolNodeError> for CommandError {
    fn from(error: ToolNodeError) -> Self {
        log_and_convert(kind_of(&error), error)
    }
}

impl From<FetchSharedBundleError> for CommandError {
    fn from(error: FetchSharedBundleError) -> Self {
        log_and_convert(CommandError::NotReached, error)
    }
}

impl From<EditorsError> for CommandError {
    fn from(error: EditorsError) -> Self {
        match error {
            EditorsError::Tools(error) => error.into(),
            EditorsError::ToolChangedSince(name) => {
                log_and_convert(CommandError::ToolChangedSince, name)
            }
            error => log_and_convert(CommandError::Refused, error),
        }
    }
}

impl From<RepositoryError> for CommandError {
    fn from(error: RepositoryError) -> Self {
        let kind = match &error {
            RepositoryError::NotReached(_) => CommandError::NotReached,
            _ => CommandError::Refused,
        };
        log_and_convert(kind, error)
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
        log_and_convert(kind, error)
    }
}

impl From<NotAToolLink> for CommandError {
    fn from(error: NotAToolLink) -> Self {
        // The link stays out of the log, which goes with an error report:
        // whoever has it can get the tool.
        log::error!("What was opened is not a link to a tool");
        CommandError::Refused(error.to_string())
    }
}

impl From<&str> for CommandError {
    fn from(refusal: &str) -> Self {
        log_and_convert(CommandError::Refused, refusal)
    }
}

macro_rules! failed {
    ($($error:ty),* $(,)?) => {$(
        impl From<$error> for CommandError {
            fn from(error: $error) -> Self {
                log_and_convert(CommandError::Failed, error)
            }
        }
    )*};
}

failed!(String, std::io::Error, tauri::Error,);

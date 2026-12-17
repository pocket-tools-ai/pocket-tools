use std::fmt::Display;

use serde::Serialize;

use crate::{
    agent_gateway::GatewayError, editors::EditorsError, links::NotALink,
    opened_files::OpenedFileError, sharing::SharingError, tools::ToolsError,
};

/// What a command fails with: what kind of failure, for the interface to
/// act on, and its message, which it shows.
#[derive(Debug, Serialize, specta::Type)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum CommandError {
    /// What was asked can't be done, as it is now.
    Refused(String),
    NoGateway(String),
    SignedOut(String),
    /// The plan of whoever is signed in has no credits left, or there is
    /// none.
    Unpaid(String),
    /// Something on this device or on the way to another did not work.
    Failed(String),
}

fn told(kind: fn(String) -> CommandError, error: impl Display) -> CommandError {
    // Tools tend to show their own message instead of this one.
    log::error!("{error}");
    kind(error.to_string())
}

impl From<ToolsError> for CommandError {
    fn from(error: ToolsError) -> Self {
        let kind = match &error {
            ToolsError::UnknownTool(_)
            | ToolsError::NotOpen(_)
            | ToolsError::Refused(_)
            | ToolsError::Tool(_)
            | ToolsError::Bundle(_) => CommandError::Refused,
            ToolsError::NoBundle
            | ToolsError::Io(_)
            | ToolsError::Node(_)
            | ToolsError::Sharing(_)
            | ToolsError::ToolNode(_)
            | ToolsError::Store(_) => CommandError::Failed,
        };
        told(kind, error)
    }
}

impl From<GatewayError> for CommandError {
    fn from(error: GatewayError) -> Self {
        let kind = match &error {
            GatewayError::NoGateway => CommandError::NoGateway,
            GatewayError::SignedOut(_) => CommandError::SignedOut,
            GatewayError::Unpaid(_) => CommandError::Unpaid,
            GatewayError::Refused(_) => CommandError::Refused,
        };
        told(kind, error)
    }
}

impl From<EditorsError> for CommandError {
    fn from(error: EditorsError) -> Self {
        match error {
            EditorsError::Tools(error) => error.into(),
            error => told(CommandError::Refused, error),
        }
    }
}

impl From<OpenedFileError> for CommandError {
    fn from(error: OpenedFileError) -> Self {
        let kind = match &error {
            OpenedFileError::Unreadable(_) => CommandError::Failed,
            OpenedFileError::TooLarge | OpenedFileError::NotATool(_) => CommandError::Refused,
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

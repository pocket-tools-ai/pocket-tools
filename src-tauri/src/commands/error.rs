use serde::Serialize;

/// What a command fails with: the error's message, which the frontend shows.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct CommandError(String);

impl<E: std::fmt::Display> From<E> for CommandError {
    fn from(error: E) -> Self {
        CommandError(error.to_string())
    }
}

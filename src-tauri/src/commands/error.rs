use serde::Serialize;

/// What a command fails with: the error's message, which the frontend shows.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct CommandError(String);

impl CommandError {
    // Not Display: that would make the blanket From below convert it into
    // itself, which Rust refuses.
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl<E: std::fmt::Display> From<E> for CommandError {
    fn from(error: E) -> Self {
        CommandError(error.to_string())
    }
}

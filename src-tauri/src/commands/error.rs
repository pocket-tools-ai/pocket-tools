use serde::Serialize;

/// What a command fails with: the error's message, which the frontend shows.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct CommandError(String);

impl<E: std::fmt::Display> From<E> for CommandError {
    fn from(error: E) -> Self {
        // Tools tend to show their own message instead of this one.
        log::error!("{error}");
        CommandError(error.to_string())
    }
}

impl CommandError {
    pub fn into_message(self) -> String {
        self.0
    }
}

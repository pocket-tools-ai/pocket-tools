//! What the shell can ask of the app. Tools never reach these: they only talk
//! to the shell, through the tool API.

pub mod blobs;
pub mod data;
pub mod editing;
mod error;
pub mod personal;
pub mod tools;

pub use error::CommandError;

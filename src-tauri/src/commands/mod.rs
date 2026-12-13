//! What the shell can ask of the app. Tools never reach these: they only talk
//! to the shell, through the tool API.

pub mod blobs;
pub mod data;
pub mod editor;
mod error;
pub mod gateway;
pub mod personal;
pub mod tools;
#[cfg(target_os = "linux")]
pub mod voice;

pub use error::CommandError;

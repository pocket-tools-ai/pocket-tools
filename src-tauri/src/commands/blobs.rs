use tauri::State;

use super::CommandError;

use crate::{blobs, filesystem::FileSystem};

/// Resolves with the hash the blob can be shown and shared by.
#[tauri::command]
pub fn put_blob(files: State<'_, FileSystem>, bytes: Vec<u8>) -> Result<String, CommandError> {
    Ok(blobs::put(&files, &bytes)?)
}

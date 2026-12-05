use tauri::State;

use crate::{blobs, filesystem::FileSystem};

/// Resolves with the hash the blob can be shown and shared by.
#[tauri::command]
pub fn put_blob(files: State<'_, FileSystem>, bytes: Vec<u8>) -> Result<String, String> {
    blobs::put(&files, &bytes).map_err(|error| error.to_string())
}

use tauri::State;

use super::CommandError;

use crate::blobs::Blobs;

/// Resolves with the hash the blob can be shown and shared by.
#[tauri::command]
pub async fn put_blob(blobs: State<'_, Blobs>, bytes: Vec<u8>) -> Result<String, CommandError> {
    Ok(blobs.put(&bytes).await?)
}

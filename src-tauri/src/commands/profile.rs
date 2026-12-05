use tauri::State;

use crate::{
    filesystem::FileSystem,
    profile::{self, Profile},
};

#[tauri::command]
pub fn get_profile(files: State<'_, FileSystem>) -> Result<Option<Profile>, String> {
    profile::read(&files).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn save_profile(files: State<'_, FileSystem>, profile: Profile) -> Result<(), String> {
    profile::write(&files, &profile).map_err(|error| error.to_string())
}

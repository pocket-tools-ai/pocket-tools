use tauri::State;

use crate::{
    node::{Node, PersonalOp},
    profile::Profile,
};

#[tauri::command]
pub fn get_profile(node: State<'_, Node>) -> Option<Profile> {
    node.personal().borrow().profile.clone()
}

#[tauri::command]
pub async fn save_profile(node: State<'_, Node>, profile: Profile) -> Result<(), String> {
    node.publish(PersonalOp::ProfileSet { profile })
        .await
        .map_err(|error| error.to_string())
}

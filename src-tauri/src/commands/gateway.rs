//! What the interface needs from the app to reach the agent gateway, which
//! holds the keys of the tool editor's models: the interface makes every
//! call there itself, as whoever it signed in.

/// None in a build without an agent gateway to reach the models through.
#[tauri::command]
#[specta::specta]
pub fn gateway_url() -> Option<String> {
    crate::agent_gateway_url()
}

/// The app's client at Google that this device signs in with. None in a
/// build that signs nobody in.
#[tauri::command]
#[specta::specta]
pub fn google_client() -> Option<crate::GoogleClient> {
    crate::google_client()
}

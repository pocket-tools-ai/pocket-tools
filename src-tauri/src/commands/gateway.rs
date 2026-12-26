/// `None` in a build without an agent gateway.
#[tauri::command]
#[specta::specta]
pub fn gateway_url() -> Option<String> {
    crate::agent_gateway_url()
}

/// `None` in a build that signs nobody in.
#[tauri::command]
#[specta::specta]
pub fn google_client() -> Option<crate::GoogleClient> {
    crate::google_client()
}

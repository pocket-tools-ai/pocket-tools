//! See `docs/outside-links.md`.

use tauri::{AppHandle, State, Url};
use tauri_plugin_opener::OpenerExt;
use tool::ToolId;
use tools_runtime::{Permission, ToolsRuntime};

use super::{CommandError, run_and_report_changed_tools};
use crate::changed::WithWhatChanged;

#[tauri::command]
#[specta::specta]
pub async fn set_outside_links_permission(
    tools: State<'_, ToolsRuntime>,
    tool_id: ToolId,
    permission: Permission,
) -> Result<WithWhatChanged<()>, CommandError> {
    run_and_report_changed_tools(
        &tools,
        Box::pin(tools.set_outside_links_permission(tool_id, permission)),
    )
    .await
}

/// In the browser, or in the app that the system has for that site.
#[tauri::command]
#[specta::specta]
pub async fn open_outside_link(app: AppHandle, url: String) -> Result<(), CommandError> {
    let url = web_address(&url).ok_or("only links to the web open outside the tool")?;
    // Not logged: it may say the address, and the log goes with an error report.
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| CommandError::Failed(error.to_string()))
}

/// The system would open anything else too, such as a file or a program.
fn web_address(url: &str) -> Option<Url> {
    let url = Url::parse(url).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_of_the_web_are_handed_to_the_system() {
        assert!(web_address("https://www.youtube.com/watch?v=abc").is_some());
        assert!(web_address("http://example.com/").is_some());
        for refused in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "intent://example.com/#Intent;end",
            "einesdebutxaca://install",
            "-h",
        ] {
            assert!(web_address(refused).is_none(), "{refused}");
        }
    }
}

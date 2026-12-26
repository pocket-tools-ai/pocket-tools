//! On a desktop each open tool has a window of its own, which loads the
//! app's tool page; a phone shows that page in the one window it has.

use tauri::{
    AppHandle, Manager, Theme, WebviewUrl, WebviewWindowBuilder, WindowEvent, window::Color,
};
use tauri_specta::Event;
use tokio::sync::Mutex;
use tool::NetworkId;

use tools_runtime::ToolsRuntime;

use crate::commands::tools::ToolClosed;

const LABEL_PREFIX: &str = "tool-";

/// Held while a tool's window opens and while a closed one's network is
/// released, so a tool closed and opened again at once keeps its network.
#[derive(Default)]
pub struct ToolWindows(Mutex<()>);

/// What a window shows before the interface draws in it: the ground of its
/// pages, light or dark as the system is, so it never flashes white first.
/// A desktop window shows Framework7's Material look, whose ground is its
/// surface for the app's colour, #1f2869.
pub fn window_background_color(theme: Theme) -> Color {
    match theme {
        Theme::Dark => Color(0x0e, 0x0e, 0x12, 255),
        _ => Color(0xfb, 0xf8, 0xfe, 255),
    }
}

/// The system's light or dark, as the app's own window has it.
fn system_theme(app: &AppHandle) -> Theme {
    app.get_webview_window("main")
        .and_then(|window| window.theme().ok())
        .unwrap_or(Theme::Light)
}

fn label(tool_id: NetworkId) -> String {
    format!("{LABEL_PREFIX}{tool_id}")
}

pub fn window_of(app: &AppHandle, tool_id: NetworkId) -> Option<tauri::WebviewWindow> {
    app.get_webview_window(&label(tool_id))
}

/// Brings the tool's window to the front, opening it if it has none, at
/// `route` inside the tool if given.
pub async fn show(
    app: &AppHandle,
    tool_id: NetworkId,
    title: &str,
    route: Option<&str>,
) -> tauri::Result<()> {
    let windows = app.state::<ToolWindows>();
    let _opening = windows.0.lock().await;
    if let Some(window) = app.get_webview_window(&label(tool_id)) {
        window.unminimize()?;
        return window.set_focus();
    }
    let mut query = reqwest::Url::parse("tauri://localhost/").expect("a URL");
    query
        .query_pairs_mut()
        .append_pair("tool", &tool_id.to_string());
    if let Some(route) = route {
        query.query_pairs_mut().append_pair("route", route);
    }
    let query = query.query().unwrap_or_default().to_string();
    let page = WebviewUrl::App(format!("index.html?{query}").into());
    let window = WebviewWindowBuilder::new(app, label(tool_id), page)
        .title(title)
        .inner_size(420.0, 820.0)
        .background_color(window_background_color(system_theme(app)))
        .build()?;
    let app = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            tauri::async_runtime::spawn(release_network(app.clone(), tool_id));
        }
    });
    Ok(())
}

async fn release_network(app: AppHandle, tool_id: NetworkId) {
    let windows = app.state::<ToolWindows>();
    let _closing = windows.0.lock().await;
    if app.get_webview_window(&label(tool_id)).is_some() {
        return;
    }
    app.state::<ToolsRuntime>().close(tool_id).await;
    let _ = ToolClosed(tool_id).emit(&app);
}

pub fn close(app: &AppHandle, tool_id: NetworkId) {
    if let Some(window) = app.get_webview_window(&label(tool_id)) {
        let _ = window.close();
    }
}

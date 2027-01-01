mod app_state;
mod bindings;
mod changed;
mod cloning;
mod commands;
mod crash_outside_rust;
mod editors;
mod error_reports;
mod filesystem;
mod github_repositories;
mod i18n;
mod identity_tool;
mod links;
mod logging;
mod microphone;
mod notifications;
mod open_requests;
mod opened_tool_files;
mod pending_installs;
mod tool_folder_addresses;
mod tool_folder_files;
#[cfg(desktop)]
mod tool_windows;

use filesystem::FileSystem;
use notifications::change_requests::Language;
use tauri::Manager;

macro_rules! run_or_build_env {
    ($name:literal) => {
        std::env::var($name)
            .ok()
            .or_else(|| option_env!($name).map(str::to_string))
    };
}

pub fn supabase(credentials: tool_node::Credentials) -> Option<supabase_relay::Supabase> {
    let url = run_or_build_env!("SUPABASE_URL").filter(|url| !url.is_empty())?;
    let key = run_or_build_env!("SUPABASE_KEY").filter(|key| !key.is_empty())?;
    Some(supabase_relay::Supabase::new(&url, &key, credentials))
}

/// n0's public relay in Europe, unless IROH_RELAY_URL names another. One relay for everyone
/// means a device is reached by its key alone.
pub fn iroh_relay() -> Option<tool_node::RelayUrl> {
    let url = run_or_build_env!("IROH_RELAY_URL")
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| "https://euc1-1.relay.n0.iroh.link.".to_string());
    url.parse()
        .inspect_err(|error| log::error!("The iroh relay {url} is no URL: {error}"))
        .ok()
}

/// An Edge Function of the Supabase project the app syncs through.
pub fn agent_gateway_url() -> Option<String> {
    let supabase = run_or_build_env!("SUPABASE_URL").filter(|url| !url.is_empty())?;
    Some(format!(
        "{}/functions/v1/agent-gateway",
        supabase.trim_end_matches('/')
    ))
}

pub fn viewer_url(language: Language) -> reqwest::Url {
    configured_viewer_url().unwrap_or_else(|| {
        let public = match language {
            Language::Catalan => links::CATALAN_VIEWER,
            Language::English => links::PUBLIC_VIEWER,
        };
        public.parse().expect("a URL")
    })
}

pub fn configured_viewer_url() -> Option<reqwest::Url> {
    run_or_build_env!("VIEWER_URL")
        .filter(|url| !url.is_empty())
        .and_then(|url| {
            url.parse()
                .inspect_err(|error| log::error!("The viewer {url} is no URL: {error}"))
                .ok()
        })
}

/// A phone's sign-in sheet gives tokens for the "web application" client. A computer's browser
/// sign-in needs the "desktop app" one's secret, which Google does not count as secret.
pub fn google_client() -> Option<GoogleClient> {
    #[cfg(mobile)]
    let client = GoogleClient {
        id: run_or_build_env!("GOOGLE_CLIENT_ID")?,
        secret: None,
    };
    #[cfg(desktop)]
    let client = GoogleClient {
        id: run_or_build_env!("GOOGLE_DESKTOP_CLIENT_ID")?,
        secret: run_or_build_env!("GOOGLE_DESKTOP_CLIENT_SECRET"),
    };
    Some(client)
}

#[derive(serde::Serialize, specta::Type)]
pub struct GoogleClient {
    pub id: String,
    pub secret: Option<String>,
}

pub fn sentry_dsn() -> Option<tauri_plugin_sentry_reporting::Dsn> {
    let dsn = run_or_build_env!("SENTRY_DSN").filter(|dsn| !dsn.is_empty())?;
    dsn.parse()
        .inspect_err(|error| log::error!("SENTRY_DSN is no DSN: {error}"))
        .ok()
}

pub fn environment() -> &'static str {
    option_env!("ENV")
        .filter(|environment| !environment.is_empty())
        .unwrap_or("development")
}

fn manage_state(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let files = FileSystem::new(app.handle())?;
    // A push may have opened it already, in this process.
    let state = tauri::async_runtime::block_on(app_state::AppState::get_or_open(files))?;
    app.manage(pending_installs::PendingInstalls::default());
    app.manage(notifications::RouteOnScreenRequests::default());
    app.manage(notifications::change_requests::NotificationLanguage::default());
    #[cfg(desktop)]
    app.manage(tool_windows::ToolWindows::default());
    app.manage(state.tools.clone());
    app.manage(editors::Editors::default());
    app.manage(github_repositories::GithubRepositories::default());
    app.manage(state.notified.clone());
    // Only now that what they read is managed: a push may have queued tool
    // events before the app started.
    if let Some(mut tool_events) = state.take_tool_events() {
        let shown_in = app.handle().clone();
        tauri::async_runtime::spawn(async move {
            use tauri_specta::Event;
            while let Some(tools_runtime::ToolEvent { tool_id, kind }) = tool_events.recv().await {
                match kind {
                    tools_runtime::ToolEventKind::Node(event) => {
                        let origin = commands::tool_calls::CallOrigin::Tool(tool_id);
                        commands::tool_calls::emit_node_event(&shown_in, &origin, event)
                    }
                    tools_runtime::ToolEventKind::FollowedQueryOutdated { followed_as } => {
                        let origin = commands::tool_calls::CallOrigin::Tool(tool_id);
                        let outdated = commands::tool_calls::QueryOutdatedEvent {
                            origin,
                            followed_as,
                        };
                        let _ = outdated.emit(&shown_in);
                    }
                    tools_runtime::ToolEventKind::Notification { hash, notification } => {
                        notifications::show(&shown_in, tool_id, &hash, notification).await
                    }
                    tools_runtime::ToolEventKind::ChangeRequestNews(news) => {
                        let showing = notifications::change_requests::show_change_request_news(
                            &shown_in, tool_id, news,
                        );
                        showing.await
                    }
                }
            }
        });
    }
    #[cfg(mobile)]
    notifications::push::start_push_registration(app.handle(), state);
    let mut changes = Box::pin(state.tools.changes());
    let app_handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        use futures::StreamExt;
        while let Some(changed) = changes.next().await {
            changed::emit_changes(&app_handle, changed.into_iter().map(Into::into));
        }
    });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // On a phone in development Tauri fetches the pages from the dev server
    // with the reqwest it shares with iroh, which iroh sets to bring no
    // cryptography of its own: without this it panics as the window opens.
    let _ = rustls::crypto::ring::default_provider().install_default();
    filesystem::init_data_dir();
    i18n::init_i18n();
    let builder = tauri::Builder::default();
    #[cfg(all(not(mobile), feature = "webdriver"))]
    let builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    #[cfg(feature = "e2e-tests")]
    let builder = builder.register_asynchronous_uri_scheme_protocol(
        "tauri",
        |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                responder
                    .respond(tool_folder_files::respond_in_app_origin(&app, request.uri()).await);
            });
        },
    );
    // A link opened while the app runs reaches the running app, except in development and
    // the e2e tests, which run several side by side. It must come before deep-link to
    // hand links over.
    #[cfg(all(not(mobile), not(feature = "e2e-tests")))]
    let builder = if tauri::is_dev() {
        builder
    } else {
        builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            let cwd = std::path::Path::new(&cwd);
            open_requests::queue_tool_files(
                app,
                opened_tool_files::tool_files_in_args(argv.into_iter().skip(1), cwd),
            );
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
    };
    let builder = builder
        .manage(microphone::ExpectedMicrophoneRequests::default())
        .on_permission_request(|webview, kind| {
            use tauri::webview::{PermissionKind, PermissionResponse};
            match kind {
                PermissionKind::Microphone => microphone::answer_request(&webview),
                _ => PermissionResponse::Default,
            }
        });
    // Without any microphone the webview says so before it asks for permission,
    // and a computer that runs the tests may have none.
    #[cfg(all(target_os = "linux", feature = "e2e-tests"))]
    let builder = builder.on_page_load(|webview, _| {
        use webkit2gtk::{SettingsExt, WebViewExt};
        let mocking = webview.with_webview(|webview| {
            if let Some(settings) = webview.inner().settings() {
                settings.set_enable_mock_capture_devices(true);
            }
        });
        mocking.expect("the page has a webview");
    });
    // Linux and Windows open a file with the app by passing it as an argument.
    let opened_queue = open_requests::OpenRequestQueue::default();
    if let Ok(cwd) = std::env::current_dir() {
        opened_queue.add_files(opened_tool_files::tool_files_in_args(
            std::env::args().skip(1),
            &cwd,
        ));
    }
    let bindings = bindings::typed_commands_and_events();
    let invoke_handler = bindings::invoke_handler(&bindings);
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_iap::init());
    builder
        .manage(opened_queue)
        .plugin(tauri_plugin_foreground_service::init())
        .plugin(tauri_plugin_install_referrer::init())
        .plugin(tauri_plugin_fs::init())
        // The coding agent calls the agent gateway past what a webview may fetch.
        .plugin(tauri_plugin_http::init())
        // The tool's page takes the taps on its links, not the plugin's script.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_google_auth::init())
        .plugin(tauri_plugin_sharekit::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_virtual_keyboard::init())
        .setup(move |app| {
            log_where_the_app_does(app.handle())?;
            // The app is worth starting without it.
            if let Err(error) = error_reports::register_sentry_reporting_plugin(app.handle()) {
                log::error!("No error reports can be sent: {error}");
            }
            bindings.mount_events(app);
            // On Linux and Windows the link scheme is registered at run time.
            #[cfg(any(target_os = "linux", windows))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                if let Err(error) = app.deep_link().register_all() {
                    log::error!("Could not register the link scheme: {error}");
                }
            }
            open_requests::start_queueing_open_requests(app.handle());
            #[cfg(desktop)]
            if let Some(window) = app.get_webview_window("main") {
                let theme = window.theme().unwrap_or(tauri::Theme::Light);
                let _ =
                    window.set_background_color(Some(tool_windows::window_background_color(theme)));
            }
            manage_state(app)
        })
        .register_asynchronous_uri_scheme_protocol(
            tool_folder_addresses::SCHEME,
            |context, request, responder| {
                let app = context.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let response = tool_folder_files::respond(
                        &app.state::<tools_runtime::ToolsRuntime>(),
                        &app.state::<editors::Editors>(),
                        request.uri(),
                    )
                    .await;
                    responder.respond(response);
                });
            },
        )
        .invoke_handler(invoke_handler)
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| match event {
            tauri::RunEvent::Exit => {
                let tools = app.state::<tools_runtime::ToolsRuntime>();
                tauri::async_runtime::block_on(tools.shut_down());
            }
            // How macOS, iOS and Android open a file with the app.
            #[cfg(any(target_os = "macos", mobile))]
            tauri::RunEvent::Opened { urls } => {
                open_requests::queue_tool_files(app, urls);
            }
            _ => {}
        });
}

/// The file before it is kept, so an error report never comes with an empty log.
const MAX_LOG_FILE_BYTES: u128 = 2 * 1024 * 1024;

fn log_where_the_app_does(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let (plugin, level, log) = tauri_plugin_log::Builder::new()
        .level(log::LevelFilter::Info)
        // iroh and its crates (iroh_gossip, iroh_relay…) log every packet at info.
        .filter(|metadata| {
            !metadata.target().starts_with("iroh") || metadata.level() <= log::Level::Warn
        })
        .max_file_size(MAX_LOG_FILE_BYTES)
        .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(1))
        // What an error report carries.
        .target(tauri_plugin_sentry_reporting::log_target(app))
        .split(app)?;
    logging::log_to(level, log);
    app.plugin(plugin)?;
    Ok(())
}

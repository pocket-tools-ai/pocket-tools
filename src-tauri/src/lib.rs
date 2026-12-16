mod agent_gateway;
mod app_node;
mod bindings;
mod changed;
mod commands;
mod editors;
mod filesystem;
mod links;
mod notifications;
mod opened_files;
mod pending_installs;
mod renders;
mod sharing;
mod tool_protocol;
mod tool_scheme;
#[cfg(desktop)]
mod tool_windows;
mod tools;
#[cfg(target_os = "linux")]
mod voice_sound;

use std::sync::Arc;

use filesystem::FileSystem;
use tauri::Manager;

macro_rules! run_or_build_env {
    ($name:literal) => {
        std::env::var($name)
            .ok()
            .or_else(|| option_env!($name).map(str::to_string))
    };
}

/// The Supabase project tools sync and share through: its URL and its
/// publishable key. Set by `just dev` to the local one, and when the app is
/// built, to the deployed one.
pub fn supabase() -> Option<supabase_relay::Supabase> {
    let url = run_or_build_env!("SUPABASE_URL").filter(|url| !url.is_empty())?;
    let key = run_or_build_env!("SUPABASE_KEY").filter(|key| !key.is_empty())?;
    Some(supabase_relay::Supabase::new(&url, &key))
}

/// The iroh relay every device homes on, so that tools' nodes reach each
/// other over the internet: n0's public one in Europe, unless IROH_RELAY_URL
/// names another. One relay for everyone means a device is reached by its
/// key alone.
pub fn iroh_relay() -> Option<tool_node::RelayUrl> {
    let url = run_or_build_env!("IROH_RELAY_URL")
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| "https://euc1-1.relay.n0.iroh.link.".to_string());
    url.parse()
        .inspect_err(|error| log::error!("The iroh relay {url} is no URL: {error}"))
        .ok()
}

/// Where the agent gateway that holds the tool editor's models answers. Set by
/// `just dev` to the local one, until there is a deployed one.
pub fn agent_gateway_url() -> Option<String> {
    run_or_build_env!("AGENT_GATEWAY_URL")
}

/// The app's client at Google that this device signs in with: on a phone
/// the "web application" one, which the phone's sheet gives tokens for; on
/// a computer the "desktop app" one, whose secret a browser sign-in needs
/// and Google does not count as secret. Set when the app is built, or run.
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

fn manage_state(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let files = FileSystem::new(app.handle())?;
    let relays = supabase().map(|supabase| supabase.relays());
    let (node, blobs) = tauri::async_runtime::block_on(async {
        let node = app_node::AppNode::open(files.credentials()?, &files.node_dir()?).await?;
        let blobs = tool_node::Blobs::open(&files.blob_store_dir()).await?;
        Ok::<_, Box<dyn std::error::Error>>((node, blobs))
    })?;
    let sharing = sharing::Sharing::new(
        blobs.clone(),
        relays.as_ref().map(|relays| relays.blobs.clone()),
    );
    let node = Arc::new(node);
    app.manage(pending_installs::PendingInstalls::default());
    #[cfg(target_os = "linux")]
    app.manage(voice_sound::VoiceSound::default());
    #[cfg(desktop)]
    app.manage(tool_windows::ToolWindows::default());
    let (tools, mut heard_from_tools) = tools::Tools::new(
        files.clone(),
        blobs.clone(),
        node.clone(),
        relays,
        iroh_relay(),
    );
    let shown_in = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        while let Some(tools::HeardFromTool { tool_id, said }) = heard_from_tools.recv().await {
            match said {
                tools::ToolSaid::Event(event) => {
                    commands::data::emit_heard_from_tool(&shown_in, tool_id, event)
                }
                tools::ToolSaid::Notification(notification) => {
                    notifications::show(&shown_in, tool_id, notification).await
                }
            }
        }
    });
    let mut changes = Box::pin(tools.changes());
    let told_in = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        use futures::StreamExt;
        while let Some(changed) = changes.next().await {
            changed::tell(&told_in, &changed);
        }
    });
    app.manage(tools);
    let gateway = agent_gateway::AgentGateway::new(agent_gateway_url());
    let (editors, mut asked_to_render) = editors::Editors::default().rendering();
    app.manage(editors);
    let renders_in = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        use tauri_specta::Event;
        while let Some(asked) = asked_to_render.recv().await {
            // Only the launcher's window renders: a tool's own window runs
            // the same interface, and would render each draft again.
            if let Err(unreachable) = asked.emit_to(&renders_in, "main") {
                let not_rendered = renders::PageShown::NothingShowedIt(unreachable.to_string());
                let editors = renders_in.state::<editors::Editors>();
                editors.render_answered(asked.request, not_rendered);
            }
        }
    });
    app.manage(gateway);
    app.manage(node);
    app.manage(sharing);
    app.manage(files);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // On a phone in development Tauri fetches the pages from the dev server
    // with the reqwest it shares with iroh, which iroh sets to bring no
    // cryptography of its own: without this it panics as the window opens.
    let _ = rustls::crypto::ring::default_provider().install_default();
    filesystem::init_data_dir();
    // To the terminal and to a file in the app's log folder, which `DATA_DIR`
    // keeps apart per instance.
    let builder = tauri::Builder::default().plugin(
        tauri_plugin_log::Builder::new()
            .level(log::LevelFilter::Info)
            // iroh and its crates (iroh_gossip, iroh_relay…) log every packet at info.
            .filter(|metadata| {
                !metadata.target().starts_with("iroh") || metadata.level() <= log::Level::Warn
            })
            .build(),
    );
    #[cfg(all(not(mobile), feature = "webdriver"))]
    let builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    #[cfg(feature = "e2e-tests")]
    let builder = builder.register_asynchronous_uri_scheme_protocol(
        "tauri",
        |context, request, responder| {
            let app = context.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                let path = request.uri().path();
                responder.respond(tool_scheme::respond_in_app_origin(&app, path).await);
            });
        },
    );
    // A link opened while the app runs reaches the running app instead of
    // starting another. Development and the e2e tests run several side by
    // side. It must come before deep-link to hand links over.
    #[cfg(all(not(mobile), not(feature = "e2e-tests")))]
    let builder = if tauri::is_dev() {
        builder
    } else {
        builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            let cwd = std::path::Path::new(&cwd);
            opened_files::arrived(app, opened_files::in_args(argv.into_iter().skip(1), cwd));
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
    };
    // WebKitGTK denies any permission nobody answers, so the tool editor's
    // voice would never hear. Only the app's own window, not a tool's, gets it.
    #[cfg(target_os = "linux")]
    let builder = builder.on_permission_request(|webview, kind| {
        use tauri::webview::{PermissionKind, PermissionResponse};
        match kind {
            PermissionKind::Microphone if webview.label() == "main" => PermissionResponse::Allow,
            _ => PermissionResponse::Default,
        }
    });
    // Linux and Windows open a file with the app by passing it as an argument.
    let opened_files = opened_files::OpenedFiles::default();
    if let Ok(cwd) = std::env::current_dir() {
        opened_files.add(opened_files::in_args(std::env::args().skip(1), &cwd));
    }
    let bindings = bindings::typed();
    let invoke_handler = bindings::invoke_handler(&bindings);
    builder
        .manage(opened_files)
        .plugin(tauri_plugin_fs::init())
        // The tool editor's coding agent calls the agent gateway from the
        // launcher's window, past what a webview may fetch.
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_deep_link::init())
        // Whoever uses the tool editor's models signs in with the phone's
        // own sheet, and buys the plan that pays for them in its store.
        .plugin(tauri_plugin_google_auth::init())
        .plugin(tauri_plugin_iap::init())
        .plugin(tauri_plugin_sharekit::init())
        .plugin(tauri_plugin_notification::init())
        .setup(move |app| {
            bindings.mount_events(app);
            // On Linux and Windows the link scheme is registered at run time.
            #[cfg(any(target_os = "linux", windows))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                if let Err(error) = app.deep_link().register_all() {
                    log::error!("Could not register the link scheme: {error}");
                }
            }
            manage_state(app)
        })
        .register_asynchronous_uri_scheme_protocol(
            tool_protocol::SCHEME,
            |context, request, responder| {
                let app = context.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let response = tool_scheme::respond(
                        &app.state::<tools::Tools>(),
                        &app.state::<editors::Editors>(),
                        request.uri().path(),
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
                let tools = app.state::<tools::Tools>();
                let node = app.state::<Arc<app_node::AppNode>>();
                tauri::async_runtime::block_on(async {
                    tools.close_all().await;
                    node.close().await;
                });
            }
            // How macOS, iOS and Android open a file with the app.
            #[cfg(any(target_os = "macos", mobile))]
            tauri::RunEvent::Opened { urls } => {
                opened_files::arrived(app, urls);
            }
            _ => {}
        });
}

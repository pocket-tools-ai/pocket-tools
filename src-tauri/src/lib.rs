mod agent_gateway;
mod app_node;
mod commands;
mod editors;
mod filesystem;
mod links;
mod opened_files;
mod pending_installs;
mod renders;
mod sharing;
mod tool_protocol;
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
pub fn supabase() -> Option<supabase::Supabase> {
    let url = run_or_build_env!("SUPABASE_URL").filter(|url| !url.is_empty())?;
    let key = run_or_build_env!("SUPABASE_KEY").filter(|key| !key.is_empty())?;
    Some(supabase::Supabase::new(&url, &key))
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
        .inspect_err(|error| eprintln!("The iroh relay {url} is no URL: {error}"))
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

#[derive(serde::Serialize)]
pub struct GoogleClient {
    pub id: String,
    pub secret: Option<String>,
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
    builder
        .manage(opened_files)
        .plugin(tauri_plugin_subscriptions::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_deep_link::init())
        // Whoever uses the tool editor's models signs in with the phone's
        // own sheet, and buys the plan that pays for them in its store.
        .plugin(tauri_plugin_google_auth::init())
        .plugin(tauri_plugin_iap::init())
        .plugin(tauri_plugin_sharekit::init())
        .setup(|app| {
            // On Linux and Windows the link scheme is registered at run time.
            #[cfg(any(target_os = "linux", windows))]
            {
                use tauri_plugin_deep_link::DeepLinkExt;
                if let Err(error) = app.deep_link().register_all() {
                    eprintln!("Could not register the link scheme: {error}");
                }
            }
            let files = FileSystem::new(app.handle())?;
            let relays = supabase().map(|supabase| supabase.relays());
            let (node, blobs) = tauri::async_runtime::block_on(async {
                let node =
                    app_node::AppNode::open(files.credentials()?, &files.node_dir()?).await?;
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
            let events = app.handle().clone();
            let announcements = app.handle().clone();
            let member_changes = app.handle().clone();
            app.manage(tools::Tools::new(tools::ToolsParts {
                files: files.clone(),
                blobs: blobs.clone(),
                node: node.clone(),
                relays,
                iroh_relay: iroh_relay(),
                deliver_ephemeral: Arc::new(move |tool_id, message| {
                    commands::data::emit_ephemeral(&events, tool_id, message)
                }),
                announce_new_operations: Arc::new(move |tool_id, new| {
                    let target = commands::data::Target::Tool(tool_id.to_string());
                    commands::data::emit_new_operations(&announcements, &target, new)
                }),
                announce_members_changed: Arc::new(move |tool_id, topic| {
                    let target = commands::data::Target::Tool(tool_id.to_string());
                    commands::data::emit_members_changed(
                        &member_changes,
                        &target,
                        &topic.to_string(),
                    )
                }),
            }));
            let gateway = agent_gateway::AgentGateway::new(agent_gateway_url());
            let renders_in = app.handle().clone();
            // Only the launcher's window renders: a tool's own window runs
            // the same interface, and would render each draft again.
            let ask_to_render: renders::AskToRender = Box::new(move |asked| {
                use tauri::Emitter;
                renders_in
                    .emit_to("main", renders::RENDER_EVENT, asked)
                    .map_err(|error| error.to_string())
            });
            app.manage(editors::Editors::new(gateway.model()).rendering_in(ask_to_render));
            app.manage(gateway);
            app.manage(node);
            app.manage(sharing);
            app.manage(files);
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(
            tool_protocol::SCHEME,
            |context, request, responder| {
                let app = context.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let response = tool_protocol::respond(
                        &*app.state::<tools::Tools>(),
                        &app.state::<editors::Editors>(),
                        request.uri().path(),
                    )
                    .await;
                    responder.respond(response);
                });
            },
        )
        .invoke_handler(tauri::generate_handler![
            commands::personal::subscribe_to_tools,
            commands::tools::delete_tool,
            commands::tools::show_tool_window,
            commands::tools::check_tool,
            commands::tools::install,
            commands::tools::cancel_install,
            commands::tools::share_tool,
            commands::tools::save_tool_file,
            commands::tools::subscribe_to_change_requests,
            commands::tools::catch_up_on_change_requests,
            commands::tools::clone_tool,
            commands::tools::take_opened_files,
            commands::editor::open_editor,
            commands::editor::open_change_request,
            commands::editor::describe_change_request,
            commands::editor::resolve_conflicts,
            commands::editor::decline_change_request,
            commands::editor::create_in_editor,
            commands::editor::rename_draft,
            commands::editor::request_change,
            commands::editor::ask_question,
            commands::editor::stop_request,
            commands::editor::finish_editing,
            commands::editor::discard_editing,
            commands::editor::draft_rendered,
            commands::gateway::voice_session,
            commands::gateway::google_client,
            commands::gateway::sign_in,
            commands::gateway::set_session,
            commands::gateway::hand_over_plan,
            commands::data::open_tool,
            commands::data::close_tool,
            commands::data::tool_call,
            #[cfg(target_os = "linux")]
            commands::voice::open_microphone,
            #[cfg(target_os = "linux")]
            commands::voice::close_microphone,
            #[cfg(target_os = "linux")]
            commands::voice::open_speaker,
            #[cfg(target_os = "linux")]
            commands::voice::play_voice,
            #[cfg(target_os = "linux")]
            commands::voice::hush_voice,
            #[cfg(target_os = "linux")]
            commands::voice::close_speaker,
        ])
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| match event {
            tauri::RunEvent::Exit => {
                let node = app.state::<Arc<app_node::AppNode>>();
                tauri::async_runtime::block_on(node.close());
            }
            // How macOS, iOS and Android open a file with the app.
            #[cfg(any(target_os = "macos", mobile))]
            tauri::RunEvent::Opened { urls } => {
                opened_files::arrived(app, urls);
            }
            _ => {}
        });
}

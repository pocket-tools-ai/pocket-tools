mod app_node;
mod blobs;
mod commands;
mod filesystem;
mod links;
mod opened_files;
mod pending_installs;
mod sharing;
mod tool_protocol;
mod tools;

use std::sync::Arc;

use filesystem::FileSystem;
use tauri::Manager;

/// Set by `just dev` to the local mailbox server, until there is a deployed one.
pub fn mailbox_url() -> Option<String> {
    std::env::var("MAILBOX_URL")
        .ok()
        .or_else(|| option_env!("MAILBOX_URL").map(str::to_string))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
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
    #[cfg(all(not(mobile), feature = "e2e-tests"))]
    let builder = builder.plugin(tauri_plugin_wdio_webdriver::init());
    // Adding a tool scans its QR code; desktops paste the link instead.
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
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
    // Linux and Windows open a file with the app by passing it as an argument.
    let opened_files = opened_files::OpenedFiles::default();
    if let Ok(cwd) = std::env::current_dir() {
        opened_files.add(opened_files::in_args(std::env::args().skip(1), &cwd));
    }
    builder
        .manage(opened_files)
        .plugin(tauri_plugin_subscriptions::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_deep_link::init())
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
            let (node, blobs, sharing, registry) = tauri::async_runtime::block_on(async {
                let node =
                    app_node::AppNode::open(files.credentials()?, &files.node_dir()?).await?;
                let blobs = blobs::Blobs::open(&files.blob_store_dir()).await?;
                let sharing =
                    sharing::Sharing::new(node.endpoint().await?, blobs.clone(), mailbox_url());
                let registry =
                    tool_registry::Registry::open(files.credentials()?, &files.registry_dir()?)
                        .await?;
                if let Some(url) = mailbox_url() {
                    registry.connect_mailbox(&url).await;
                }
                Ok::<_, Box<dyn std::error::Error>>((node, blobs, sharing, registry))
            })?;
            let node = Arc::new(node);
            let registry = Arc::new(registry);
            app.manage(pending_installs::PendingInstalls::default());
            let events = app.handle().clone();
            let tools = tools::Tools::new(tools::ToolsParts {
                files: files.clone(),
                blobs: blobs.clone(),
                node: node.clone(),
                registry: registry.clone(),
                sharing: sharing.clone(),
                mailbox_url: mailbox_url(),
                deliver_ephemeral: Arc::new(move |tool_id, message| {
                    commands::data::emit_ephemeral(&events, tool_id, message)
                }),
            });
            // Follows every tool's topic for new versions from now on.
            let starting = tools.clone();
            tauri::async_runtime::spawn(async move { starting.start().await });
            app.manage(tools);
            app.manage(node);
            app.manage(registry);
            app.manage(blobs);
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
                        &app.state::<blobs::Blobs>(),
                        &app.state::<FileSystem>(),
                        request.uri().path(),
                    )
                    .await;
                    responder.respond(response);
                });
            },
        )
        .register_asynchronous_uri_scheme_protocol(
            tool_protocol::BLOBS_SCHEME,
            |context, request, responder| {
                let app = context.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let response = tool_protocol::respond_with_blob(
                        &app.state::<blobs::Blobs>(),
                        request.uri().path(),
                    )
                    .await;
                    responder.respond(response);
                });
            },
        )
        .invoke_handler(tauri::generate_handler![
            commands::personal::subscribe_to_tools,
            commands::blobs::put_blob,
            commands::tools::delete_tool,
            commands::tools::check_tool,
            commands::tools::install,
            commands::tools::cancel_install,
            commands::tools::share_tool,
            commands::tools::edit_tool,
            commands::tools::tool_status,
            commands::tools::change_requests,
            commands::tools::accept_change_request,
            commands::tools::clone_tool,
            commands::tools::take_opened_files,
            commands::data::open_tool,
            commands::data::close_tool,
            commands::data::open_topic,
            commands::data::create_operation,
            commands::data::list_topics,
            commands::data::subscribe_to_logs,
            commands::data::create_space,
            commands::data::join_space,
            commands::data::author,
            commands::data::carried_over,
            commands::data::key_bundle,
            commands::data::add_member,
            commands::data::remove_member,
            commands::data::subscribe_to_members,
            commands::data::send_ephemeral,
        ])
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| match event {
            tauri::RunEvent::Exit => {
                let node = app.state::<Arc<app_node::AppNode>>();
                tauri::async_runtime::block_on(node.close());
                let registry = app.state::<Arc<tool_registry::Registry>>();
                tauri::async_runtime::block_on(registry.close());
            }
            // How macOS, iOS and Android open a file with the app.
            #[cfg(any(target_os = "macos", mobile))]
            tauri::RunEvent::Opened { urls } => {
                opened_files::arrived(app, urls);
            }
            _ => {}
        });
}

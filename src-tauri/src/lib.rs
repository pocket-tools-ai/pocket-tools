mod blobs;
mod commands;
mod editing;
mod filesystem;
mod open_tools;
mod profile;
mod tool_protocol;
mod tools;

use std::sync::Arc;

use filesystem::FileSystem;
use sandbox::QuickJsSandbox;
use schema::JsonSchemaValidator;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    filesystem::init_data_dir();
    tauri::Builder::default()
        .plugin(tauri_plugin_subscriptions::init())
        .setup(|app| {
            let files = FileSystem::new(app.handle())?;
            // One of each serves every tool, so their caches stay warm.
            app.manage(Arc::new(JsonSchemaValidator::default()));
            app.manage(Arc::new(QuickJsSandbox::default()));
            app.manage(tools::LoadedTools::new(files.clone()));
            app.manage(files);
            app.manage(editing::EditingSessions::default());
            app.manage(open_tools::OpenTools::default());
            Ok(())
        })
        .register_uri_scheme_protocol(tool_protocol::SCHEME, |context, request| {
            let files = context.app_handle().state::<FileSystem>();
            tool_protocol::respond(&files, request.uri().path())
        })
        .register_uri_scheme_protocol(tool_protocol::BLOBS_SCHEME, |context, request| {
            let files = context.app_handle().state::<FileSystem>();
            tool_protocol::respond_with_blob(&files, request.uri().path())
        })
        .invoke_handler(tauri::generate_handler![
            commands::profile::get_profile,
            commands::profile::save_profile,
            commands::blobs::put_blob,
            commands::tools::list_tools,
            commands::tools::create_tool,
            commands::tools::delete_tool,
            commands::editing::request_change,
            commands::editing::end_editing_session,
            commands::data::open_tool,
            commands::data::close_tool,
            commands::data::open_topic,
            commands::data::create_operation,
            commands::data::subscribe_to_topics,
            commands::data::subscribe_to_authors,
            commands::data::subscribe_to_log,
        ])
        .run(tauri::generate_context!())
        .expect("the app could not start");
}

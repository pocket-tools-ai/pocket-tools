//! What the interface calls and hears, said once: the app answers from these
//! lists, and `ui/src/lib/bindings.ts` is written from them.

use tauri::{Wry, ipc::Invoke};
use tauri_specta::{Builder, collect_commands, collect_events};

use crate::{changed, commands, open_requests};

pub fn typed() -> Builder<Wry> {
    Builder::new()
        .commands(collect_commands![
            commands::identity::installed_tools,
            commands::identity::identity_name,
            commands::identity::identity_avatar_jpeg,
            commands::identity::save_identity,
            commands::identity::identity_permissions,
            commands::identity::set_identity_permission,
            commands::tools::tool,
            commands::microphone::set_microphone_permission,
            commands::microphone::expect_microphone_request,
            commands::tools::change_requests_to_answer,
            commands::tools::my_newest_change_request,
            commands::tools::delete_tool,
            commands::tools::show_tool_window,
            commands::tools::check_tool_link,
            commands::tools::check_tool_file,
            commands::tools::install,
            commands::tools::cancel_install,
            commands::tools::share_tool,
            commands::tools::save_tool_file,
            commands::tools::catch_up_on_change_requests,
            commands::tools::clone_tool,
            open_requests::take_open_requests,
            open_requests::fix_tool_in_launcher,
            commands::editor::open_editor,
            commands::editor::open_change_request,
            commands::editor::decline_change_request,
            commands::editor::create_in_editor,
            commands::editor::draft,
            commands::editor::rename_draft,
            commands::editor::attempt_begin,
            commands::editor::attempt_list_tools,
            commands::editor::attempt_list_files,
            commands::editor::attempt_read_file,
            commands::editor::attempt_list_repository_files,
            commands::editor::attempt_read_repository_file,
            commands::editor::attempt_copy_from_repository,
            commands::editor::attempt_write_file,
            commands::editor::attempt_edit_file,
            commands::editor::attempt_delete_file,
            commands::editor::attempt_try_function,
            commands::editor::attempt_check,
            commands::editor::attempt_is_unchecked,
            commands::editor::attempt_failing_check,
            commands::editor::attempt_commit,
            commands::editor::attempt_abort,
            commands::editor::conversation,
            commands::editor::keep_conversation,
            commands::editor::create_tool,
            commands::editor::publish_new_version,
            commands::editor::create_change_request,
            commands::editor::accept_change_request,
            commands::editor::save_other_tools,
            commands::editor::discard_editing,
            commands::gateway::gateway_url,
            commands::gateway::google_client,
            commands::error_reports::can_send_error_reports,
            commands::tool_calls::open_tool,
            commands::tool_calls::close_tool,
            commands::tool_calls::tool_call,
            commands::bridged_calls::get_bridged_call_permissions,
            commands::bridged_calls::set_bridged_call_permissions,
            commands::bridged_calls::set_preferred_bridged_call_target,
            commands::notifications::answer_route_on_screen,
        ])
        .events(collect_events![
            changed::Changed,
            commands::tool_calls::NewOperationsEvent,
            commands::tool_calls::MembersChangedEvent,
            commands::tool_calls::EphemeralEvent,
            commands::tools::ToolClosed,
            open_requests::OpenRequestArrived,
            crate::notifications::RouteOnScreenRequested,
        ])
        // What `tool_call` answers as plain JSON: no typed command names
        // them.
        .typ::<tool::api::TopicLog>()
        .typ::<tool::api::LoggedOp>()
        .typ::<tool::api::Member>()
}

fn of_the_app<F>(handler: F) -> F
where
    F: Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
{
    handler
}

macro_rules! called_by_name {
    ($($(#[$only:meta])? $module:ident :: $command:ident),* $(,)?) => {
        (
            [$($(#[$only])? stringify!($command)),*],
            of_the_app(tauri::generate_handler![
                $($(#[$only])? commands::$module::$command),*
            ]),
        )
    };
}

/// Answers every command: the typed ones, and those the interface calls by
/// name.
pub fn invoke_handler(
    typed: &Builder<Wry>,
) -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    let typed = typed.invoke_handler();
    // specta can't describe the raw bytes the voice goes as, and the voice
    // is there on Linux only, where the bindings must read the same as
    // anywhere.
    let (names, by_name) = called_by_name![
        #[cfg(target_os = "linux")]
        voice::open_microphone,
        #[cfg(target_os = "linux")]
        voice::close_microphone,
        #[cfg(target_os = "linux")]
        voice::open_speaker,
        #[cfg(target_os = "linux")]
        voice::play_voice,
        #[cfg(target_os = "linux")]
        voice::stop_playing_voice,
        #[cfg(target_os = "linux")]
        voice::close_speaker,
    ];
    move |invoke| {
        if names.contains(&invoke.message.command()) {
            by_name(invoke)
        } else {
            typed(invoke)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use specta_typescript::Typescript;

    use super::*;

    const COMMITTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/src/lib/bindings.ts");

    /// `just bindings` runs this with `UPDATE_BINDINGS` set, which writes the
    /// file instead of failing.
    #[test]
    fn the_committed_bindings_are_the_generated_ones() {
        let folder = tempfile::tempdir().unwrap();
        let generated = folder.path().join("bindings.ts");
        typed()
            // One shape per type: nothing here is written one way and read
            // another.
            .disable_serde_phases()
            // They cross as JSON numbers either way: lengths, positions and
            // millisecond timestamps, all far below 2^53.
            .dangerously_cast_bigints_to_number()
            .export(Typescript::default(), &generated)
            .unwrap();
        let generated = fs::read_to_string(generated).unwrap();

        if std::env::var_os("UPDATE_BINDINGS").is_some() {
            fs::write(COMMITTED, &generated).unwrap();
        }

        let committed = fs::read_to_string(Path::new(COMMITTED)).unwrap_or_default();
        assert!(
            committed == generated,
            "ui/src/lib/bindings.ts is not what the commands, events and types give: run `just bindings`"
        );
    }
}

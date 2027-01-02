use tauri::{Wry, ipc::Invoke};
use tauri_specta::{Builder, collect_commands, collect_events};

use crate::{changed, commands, open_requests};

pub fn typed_commands_and_events() -> Builder<Wry> {
    Builder::new()
        .commands(collect_commands![
            commands::identity::installed_tools,
            commands::identity::broken_tools,
            commands::identity::broken_tool,
            commands::identity::identity_name,
            commands::identity::identity_avatar_jpeg,
            commands::identity::save_identity,
            commands::identity::identity_permissions,
            commands::identity::set_identity_permission,
            commands::tools::tool,
            commands::microphone::set_microphone_permission,
            commands::microphone::expect_microphone_request,
            commands::outside_links::set_outside_links_permission,
            commands::outside_links::open_outside_link,
            commands::external_domains::external_domain_icon,
            commands::external_domains::set_external_domain_permission,
            commands::tools::change_requests_to_answer,
            commands::tools::my_change_requests,
            commands::tools::withdraw_change_request,
            commands::tools::dismiss_change_request,
            commands::tools::mark_change_request_answers_seen,
            commands::notifications::use_notification_language,
            commands::tools::tool_authors,
            commands::tools::author_avatar_jpeg,
            commands::tools::author_requests,
            commands::tools::ask_to_be_author,
            commands::tools::accept_author,
            commands::tools::decline_author,
            commands::tools::remove_author,
            commands::tools::delete_tool,
            commands::tools::show_tool_window,
            commands::tools::tool_link_in_text,
            commands::tools::check_tool_link,
            commands::tools::check_tool_file,
            commands::tools::install,
            commands::tools::cancel_install,
            commands::tools::invite_link,
            commands::tools::reset_invite_link,
            commands::tools::catch_up_on_change_requests,
            commands::tools::clone_tool,
            open_requests::take_open_requests,
            open_requests::forget_tool_the_app_was_installed_for,
            open_requests::fix_tool_in_launcher,
            commands::editor::open_editor,
            commands::editor::open_change_request,
            commands::editor::open_merge,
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
            commands::editor::attempt_try_query_or_mutation,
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
            commands::editor::publish_merge,
            commands::editor::discard_editing,
            commands::gateway::gateway_url,
            commands::gateway::google_client,
            commands::error_reports::can_send_error_reports,
            commands::error_reports::last_crash_outside_rust,
            commands::error_reports::forget_crash_outside_rust,
            commands::tool_calls::open_tool,
            commands::tool_calls::close_tool,
            commands::tool_calls::tool_call,
            commands::bridged_calls::get_bridged_call_permissions,
            commands::bridged_calls::set_bridged_call_permissions,
            commands::bridged_calls::set_preferred_bridged_call_target,
            commands::notifications::answer_route_on_screen,
            commands::notifications::set_preferred_languages,
        ])
        .events(collect_events![
            changed::Changed,
            commands::tool_calls::NewOperationsEvent,
            commands::tool_calls::MembersChangedEvent,
            commands::tool_calls::EphemeralEvent,
            commands::tool_calls::QueryOutdatedEvent,
            commands::tools::ToolClosed,
            open_requests::OpenRequestArrived,
            crate::notifications::RouteOnScreenRequested,
        ])
        // `tool_call` answers with these as plain JSON, so no command's type names them.
        .typ::<tool::api::TopicLog>()
        .typ::<tool::api::LoggedOp>()
        .typ::<tool::api::Member>()
}

pub fn invoke_handler(
    typed: &Builder<Wry>,
) -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    typed.invoke_handler()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use specta_typescript::Typescript;

    use super::*;

    const COMMITTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/src/lib/bindings.ts");

    /// `just bindings` runs this with `UPDATE_BINDINGS` set, to write the file.
    #[test]
    fn the_committed_bindings_are_the_generated_ones() {
        let folder = tempfile::tempdir().unwrap();
        let generated = folder.path().join("bindings.ts");
        typed_commands_and_events()
            // Nothing here is written one way and read another.
            .disable_serde_phases()
            // Lengths, positions and millisecond timestamps, all far below 2^53.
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

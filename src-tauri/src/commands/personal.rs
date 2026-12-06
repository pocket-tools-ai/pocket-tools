use futures::Stream;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_subscriptions::subscription;

use super::CommandError;

use crate::{
    app_node::{AppNode, Personal, PersonalOp},
    loaded_tools::LoadedTools,
    profile::Profile,
    tools::InstalledTool,
};

/// What the personal space holds, with each tool's current name.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PersonalView {
    profile: Option<Profile>,
    tools: Vec<InstalledTool>,
}

fn view_of(personal: &Personal, loaded: &LoadedTools) -> PersonalView {
    let tools = personal
        .tools
        .iter()
        .filter_map(|installed| {
            let tool = loaded.get(&installed.tool_id).ok()?;
            Some(InstalledTool {
                id: installed.tool_id.clone(),
                name: tool.manifest.name.clone(),
            })
        })
        .collect();
    PersonalView {
        profile: personal.profile.clone(),
        tools,
    }
}

/// The profile and installed tools, now and after each change, including a
/// tool renamed by changing its files.
#[subscription]
pub async fn subscribe_to_personal(
    app: AppHandle,
    node: State<'_, AppNode>,
    loaded: State<'_, LoadedTools>,
) -> Result<impl Stream<Item = Result<PersonalView, String>> + use<>, CommandError> {
    let mut personal = node.personal();
    let mut tools_changed = loaded.changes();
    Ok(async_stream::stream! {
        loop {
            let view = view_of(&personal.borrow_and_update(), &app.state::<LoadedTools>());
            yield Ok(view);
            tokio::select! {
                changed = personal.changed() => if changed.is_err() { break },
                changed = tools_changed.changed() => if changed.is_err() { break },
            }
        }
    })
}

#[tauri::command]
pub async fn save_profile(node: State<'_, AppNode>, profile: Profile) -> Result<(), CommandError> {
    Ok(node.publish(PersonalOp::ProfileSet { profile }).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app_node::Installation,
        filesystem::FileSystem,
        tools::{self, ToolDraft, create_from_template},
    };

    #[test]
    fn a_renamed_tool_shows_its_new_name() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let draft = ToolDraft {
            template: "app".to_string(),
            name: "Compra".to_string(),
            purpose: String::new(),
        };
        let created = create_from_template(&files, &draft).unwrap();
        let personal = Personal {
            profile: None,
            tools: vec![Installation::of(&created.id, &loaded.get(&created.id).unwrap()).unwrap()],
        };
        assert_eq!(view_of(&personal, &loaded).tools[0].name, "Compra");

        // As an edit by the coding agent would.
        let mut bundle = loaded.get(&created.id).unwrap().bundle();
        bundle
            .edit("manifest.json", "\"Compra\"", "\"Mercat\"")
            .unwrap();
        tools::save(&files, &created.id, &bundle).unwrap();
        loaded.forget(&created.id);
        assert_eq!(view_of(&personal, &loaded).tools[0].name, "Mercat");
    }
}

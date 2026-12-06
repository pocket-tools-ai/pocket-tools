use futures::Stream;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_subscriptions::subscription;

use super::CommandError;

use crate::{
    app_node::{AppNode, Personal},
    loaded_tools::LoadedTools,
    tools::InstalledTool,
};

/// The installed tools, with each one's current name.
fn tools_in(personal: &Personal, loaded: &LoadedTools) -> Vec<InstalledTool> {
    personal
        .tools
        .iter()
        .filter_map(|installed| {
            let tool = loaded.get(&installed.tool_id).ok()?;
            Some(InstalledTool {
                id: installed.tool_id.clone(),
                name: tool.manifest.name.clone(),
            })
        })
        .collect()
}

/// The installed tools, now and after each change, including a tool renamed
/// by changing its files.
#[subscription]
pub async fn subscribe_to_tools(
    app: AppHandle,
    node: State<'_, AppNode>,
    loaded: State<'_, LoadedTools>,
) -> Result<impl Stream<Item = Result<Vec<InstalledTool>, String>> + use<>, CommandError> {
    let mut personal = node.personal();
    let mut tools_changed = loaded.changes();
    Ok(async_stream::stream! {
        loop {
            let tools = tools_in(&personal.borrow_and_update(), &app.state::<LoadedTools>());
            yield Ok(tools);
            tokio::select! {
                changed = personal.changed() => if changed.is_err() { break },
                changed = tools_changed.changed() => if changed.is_err() { break },
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app_node::Installation,
        filesystem::FileSystem,
        tools::{self, installed_for_tests},
    };

    #[test]
    fn a_renamed_tool_shows_its_new_name() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let created = installed_for_tests(&files, "Compra");
        let personal = Personal {
            tools: vec![Installation::of(&created.id, &loaded.get(&created.id).unwrap()).unwrap()],
        };
        assert_eq!(tools_in(&personal, &loaded)[0].name, "Compra");

        let manifest = tools::tool_dir(&files, &created.id)
            .unwrap()
            .join("manifest.json");
        std::fs::write(&manifest, r#"{ "name": "Mercat", "icon": "icon.svg" }"#).unwrap();
        loaded.forget(&created.id);
        assert_eq!(tools_in(&personal, &loaded)[0].name, "Mercat");
    }
}

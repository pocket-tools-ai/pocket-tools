use futures::Stream;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_subscriptions::subscription;

use super::CommandError;

use crate::{
    app_node::{AppNode, Installation},
    loaded_tools::LoadedTools,
    tools::InstalledTool,
};

/// The installed tools, with each one's current name.
async fn tools_in(installed: &[Installation], loaded: &LoadedTools) -> Vec<InstalledTool> {
    let mut tools = Vec::new();
    for installation in installed {
        if let Ok(tool) = loaded.get(&installation.tool_id).await {
            tools.push(InstalledTool {
                id: installation.tool_id.clone(),
                name: tool.manifest.name.clone(),
            });
        }
    }
    tools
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
            let installed = personal.borrow_and_update().tools.clone();
            let tools = tools_in(&installed, &app.state::<LoadedTools>()).await;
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
        app_node::{Installation, Personal},
        filesystem::FileSystem,
        tools::{self, installed_for_tests},
    };

    #[tokio::test]
    async fn a_renamed_tool_shows_its_new_name() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let created = installed_for_tests(&files, "Compra");
        let personal = Personal {
            tools: vec![
                Installation::of(&created.id, &loaded.get(&created.id).await.unwrap()).unwrap(),
            ],
        };
        assert_eq!(tools_in(&personal.tools, &loaded).await[0].name, "Compra");

        let manifest = tools::tool_dir(&files, &created.id)
            .unwrap()
            .join("manifest.json");
        std::fs::write(&manifest, r#"{ "name": "Mercat", "icon": "icon.svg" }"#).unwrap();
        loaded.forget(&created.id);
        assert_eq!(tools_in(&personal.tools, &loaded).await[0].name, "Mercat");
    }
}

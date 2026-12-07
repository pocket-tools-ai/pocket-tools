use std::{collections::HashMap, fs, io, path::PathBuf, sync::Mutex};

use serde::{Deserialize, Serialize};
use tool::{BundleError, Tool, ToolBundle, ToolError};

use crate::filesystem::FileSystem;
use crate::{app_node::Installation, loaded_tools::LoadedTools};

/// What a shared bundle may unpack to, so a stranger's link can't fill the
/// device.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledTool {
    pub id: String,
    pub name: String,
}

#[derive(thiserror::Error, Debug)]
pub enum ToolsError {
    #[error("{0} is not a tool on this device")]
    UnknownTool(String),
    #[error("that install is no longer pending")]
    NoSuchPendingInstall,
    #[error("the zip this tool was installed from is not on this device")]
    NoZip,
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    Bundle(#[from] BundleError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// Tool ids come from the frontend and from URLs, and become folder names.
pub fn tool_dir(files: &FileSystem, tool_id: &str) -> Result<PathBuf, ToolsError> {
    if uuid::Uuid::parse_str(tool_id).is_err() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(files.tools_dir().join(tool_id))
}

/// A tool shared through a link or a file, known to work, and installed only
/// once the person agrees.
pub struct PendingInstall {
    bundle: ToolBundle,
    pub tool: Tool,
    zip: Vec<u8>,
    zip_hash: String,
}

impl PendingInstall {
    /// Reading the tool refuses one whose rules don't compile or whose
    /// scenarios don't hold. Plays those scenarios: call it off the async
    /// runtime.
    pub fn check(zip: &[u8]) -> Result<Self, ToolsError> {
        let tool = ToolBundle::from_zip(zip, MAX_UNPACKED_BYTES)?.compile()?;
        let bundle = tool.bundle();
        // The same zip whatever made the one received, so the hash installs
        // are recorded, kept and shared by is the same for the same tool.
        let zip = bundle.to_zip()?;
        Ok(Self {
            bundle,
            tool,
            zip_hash: blake3::hash(&zip).to_hex().to_string(),
            zip,
        })
    }

    pub fn zip(&self) -> &[u8] {
        &self.zip
    }

    /// The tool already installed from the same zip, which is not installed
    /// twice.
    pub fn installed_as(&self, installed: &[Installation]) -> Option<InstalledTool> {
        let same = installed
            .iter()
            .find(|tool| tool.bundle_hash == self.zip_hash)?;
        Some(InstalledTool {
            id: same.tool_id.clone(),
            name: self.tool.manifest.name.clone(),
        })
    }

    pub fn install(
        self,
        files: &FileSystem,
        installed: &[Installation],
    ) -> Result<InstalledTool, ToolsError> {
        if let Some(same) = self.installed_as(installed) {
            return Ok(same);
        }
        let id = uuid::Uuid::new_v4().to_string();
        self.bundle.write_to_dir(&tool_dir(files, &id)?)?;
        Ok(InstalledTool {
            id,
            name: self.tool.manifest.name,
        })
    }
}

/// Tools waiting for the person to agree to install them, or not.
#[derive(Default)]
pub struct PendingInstalls(Mutex<HashMap<String, PendingInstall>>);

impl PendingInstalls {
    pub fn keep(&self, pending: PendingInstall) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        self.0
            .lock()
            .expect("never poisoned")
            .insert(id.clone(), pending);
        id
    }

    pub fn take(&self, pending_id: &str) -> Option<PendingInstall> {
        self.0.lock().expect("never poisoned").remove(pending_id)
    }
}

#[cfg(test)]
fn install_zip(
    files: &FileSystem,
    installed: &[Installation],
    zip: &[u8],
) -> Result<InstalledTool, ToolsError> {
    PendingInstall::check(zip)?.install(files, installed)
}

pub fn load(files: &FileSystem, tool_id: &str) -> Result<Tool, ToolsError> {
    let dir = tool_dir(files, tool_id)?;
    if !dir.is_dir() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(ToolBundle::from_dir(&dir)?.compile()?)
}

fn delete(files: &FileSystem, tool_id: &str) -> Result<(), ToolsError> {
    fs::remove_dir_all(tool_dir(files, tool_id)?)?;
    Ok(())
}

/// Removes the tool from this device. Tools that only look different share
/// their data, so the data goes with the last of them.
pub fn uninstall(
    files: &FileSystem,
    loaded: &LoadedTools,
    installed: &[Installation],
    tool_id: &str,
) -> Result<(), ToolsError> {
    // As recorded, so a tool whose files no longer compile can still go.
    let network = installed
        .iter()
        .find(|tool| tool.tool_id == tool_id)
        .map(|tool| tool.network_id.clone())
        .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
    delete(files, tool_id)?;
    loaded.forget(tool_id);
    let shared = installed
        .iter()
        .any(|other| other.tool_id != tool_id && other.network_id == network);
    if !shared {
        fs::remove_dir_all(files.network_dir(&network)?)?;
    }
    Ok(())
}

/// A small tool, installed as if from a shared zip.
#[cfg(test)]
pub(crate) fn installed_for_tests(files: &FileSystem, name: &str) -> InstalledTool {
    let manifest = format!(r#"{{ "name": "{name}", "icon": "icon.svg" }}"#);
    let tool_files = [
        ("manifest.json", manifest.as_str()),
        ("icon.svg", "<svg/>"),
        ("index.html", "<h1>Hola</h1>"),
        ("topics/items/topic.json", r#"{ "private": false }"#),
        (
            "topics/items/ops/add-item/schema.json",
            r#"{ "type": "object", "required": ["text"] }"#,
        ),
        (
            "topics/items/ops/add-item/validate.js",
            "export function validate(op) { return op.payload.text.length > 0; }",
        ),
    ];
    let bundle = ToolBundle::new(
        tool_files
            .into_iter()
            .map(|(path, contents)| (path.to_string(), contents.as_bytes().to_vec()))
            .collect(),
    )
    .unwrap();
    install_zip(files, &[], &bundle.to_zip().unwrap()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_shared_bundle_installs_once() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let original = installed_for_tests(&files, "Compra");
        let zip = loaded
            .get(&original.id)
            .await
            .unwrap()
            .bundle()
            .to_zip()
            .unwrap();

        let (_their_folder, their_files) = FileSystem::temporary();
        let their_loaded = LoadedTools::new(their_files.clone());
        let installed = install_zip(&their_files, &[], &zip).unwrap();
        assert_eq!(installed.name, "Compra");
        let recorded = Installation::of(
            &installed.id,
            &their_loaded.get(&installed.id).await.unwrap(),
        )
        .unwrap();
        let again = install_zip(&their_files, &[recorded], &zip).unwrap();
        assert_eq!(again, installed);
    }

    #[tokio::test]
    async fn a_broken_tool_is_refused_with_what_is_wrong() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let sound = installed_for_tests(&files, "Compra");
        let mut bundle = loaded.get(&sound.id).await.unwrap().bundle();
        bundle
            .edit(
                "topics/items/ops/add-item/validate.js",
                "export function validate(op)",
                "export function validate(op",
            )
            .unwrap();
        let refused = install_zip(&files, &[], &bundle.to_zip().unwrap());
        assert!(
            matches!(&refused, Err(ToolsError::Tool(ToolError::Rules(problems)))
                if problems[0].file == "topics/items/ops/add-item/validate.js"),
            "{refused:?}"
        );
        let mut wrong_name = loaded.get(&sound.id).await.unwrap().bundle();
        wrong_name
            .edit(
                "topics/items/ops/add-item/validate.js",
                "export function validate(op)",
                "export function check(op)",
            )
            .unwrap();
        let refused = install_zip(&files, &[], &wrong_name.to_zip().unwrap());
        assert!(
            matches!(&refused, Err(ToolsError::Tool(ToolError::Rules(problems)))
                if problems[0].kind == tool::ProblemKind::NotExported("validate".to_string())),
            "{refused:?}"
        );
        let not_a_tool = install_zip(&files, &[], b"not a zip");
        assert!(not_a_tool.is_err());
    }

    #[tokio::test]
    async fn rules_that_look_up_other_operations_install() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let sound = installed_for_tests(&files, "Compra");
        let mut bundle = loaded.get(&sound.id).await.unwrap().bundle();
        bundle
            .create(
                "topics/items/ops/favourite/schema.json",
                r#"{ "type": "object", "required": ["recipe"] }"#,
            )
            .unwrap();
        bundle
            .create(
                "topics/items/ops/favourite/validate.js",
                "export function validate(op, ctx) { return ctx.get(op.payload.recipe) !== null; }",
            )
            .unwrap();
        let installed = install_zip(&files, &[], &bundle.to_zip().unwrap());
        assert!(installed.is_ok(), "{installed:?}");
    }

    #[test]
    fn a_tool_id_cannot_point_outside_the_tools_folder() {
        let (_folder, files) = FileSystem::temporary();
        assert!(matches!(
            delete(&files, "../credentials.json"),
            Err(ToolsError::UnknownTool(_))
        ));
    }
}

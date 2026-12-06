use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use include_dir::{Dir, include_dir};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tool::{BundleError, Manifest, Tool, ToolBundle, ToolError};

use crate::app_node::Installation;
use crate::filesystem::FileSystem;

static TEMPLATES: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../toolkit/templates");

const MANIFEST_PATH: &str = "manifest.json";
/// What a shared bundle may unpack to, so a stranger's link can't fill the
/// device.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledTool {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ToolDraft {
    pub template: String,
    pub name: String,
    /// What the person said the tool is for, in a sentence or two.
    pub purpose: String,
}

#[derive(thiserror::Error, Debug)]
pub enum ToolsError {
    #[error("there is no template called {0}")]
    UnknownTemplate(String),
    #[error("{0} is not a tool on this device")]
    UnknownTool(String),
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error(transparent)]
    Bundle(#[from] BundleError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// Installed tools as parsed from disk, so reading and writing their data
/// doesn't reload every file each time.
pub struct LoadedTools {
    files: FileSystem,
    by_id: Mutex<HashMap<String, Arc<Tool>>>,
    /// Counts tools whose files changed, so what shows them can look again.
    changes: watch::Sender<u64>,
}

impl LoadedTools {
    pub fn new(files: FileSystem) -> Self {
        LoadedTools {
            files,
            by_id: Mutex::new(HashMap::new()),
            changes: watch::Sender::default(),
        }
    }

    pub fn get(&self, tool_id: &str) -> Result<Arc<Tool>, ToolsError> {
        let mut by_id = self
            .by_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(tool) = by_id.get(tool_id) {
            return Ok(tool.clone());
        }
        let tool = Arc::new(load(&self.files, tool_id)?);
        by_id.insert(tool_id.to_string(), tool.clone());
        Ok(tool)
    }

    /// For when the tool's files change on disk.
    pub fn forget(&self, tool_id: &str) {
        let mut by_id = self
            .by_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        by_id.remove(tool_id);
        drop(by_id);
        self.changes.send_modify(|count| *count += 1);
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }
}

/// Tool ids come from the frontend and from URLs, and become folder names.
pub fn tool_dir(files: &FileSystem, tool_id: &str) -> Result<PathBuf, ToolsError> {
    if uuid::Uuid::parse_str(tool_id).is_err() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(files.tools_dir().join(tool_id))
}

fn template_files(template: &str) -> Result<BTreeMap<String, Vec<u8>>, ToolsError> {
    let dir = TEMPLATES
        .get_dir(template)
        .ok_or_else(|| ToolsError::UnknownTemplate(template.to_string()))?;
    let mut files = BTreeMap::new();
    collect_embedded_files(dir, dir.path(), &mut files);
    Ok(files)
}

fn collect_embedded_files(dir: &Dir<'_>, root: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    for file in dir.files() {
        let relative = file.path().strip_prefix(root).expect("walked from root");
        let parts: Vec<_> = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        files.insert(parts.join("/"), file.contents().to_vec());
    }
    for child in dir.dirs() {
        collect_embedded_files(child, root, files);
    }
}

pub fn create_from_template(
    files: &FileSystem,
    draft: &ToolDraft,
) -> Result<InstalledTool, ToolsError> {
    let mut tool_files = template_files(&draft.template)?;
    let mut manifest: Manifest = serde_json::from_slice(&tool_files[MANIFEST_PATH])?;
    manifest.name = draft.name.clone();
    tool_files.insert(
        MANIFEST_PATH.to_string(),
        serde_json::to_vec_pretty(&manifest)?,
    );

    let bundle = ToolBundle::new(tool_files)?;
    let created = bundle.tool()?;
    let id = uuid::Uuid::new_v4().to_string();
    bundle.write_to_dir(&tool_dir(files, &id)?)?;
    Ok(InstalledTool {
        id,
        name: created.manifest.name,
    })
}

/// Installs a tool someone shared as a zip. A tool already installed from the
/// same files is not installed twice.
pub fn install_zip(
    files: &FileSystem,
    installed: &[Installation],
    zip: &[u8],
) -> Result<InstalledTool, ToolsError> {
    let bundle = ToolBundle::from_zip(zip, MAX_UNPACKED_BYTES)?;
    let shared = bundle.tool()?;
    let zip_hash = blake3::hash(zip).to_hex().to_string();
    if let Some(same) = installed.iter().find(|tool| tool.bundle_hash == zip_hash) {
        return Ok(InstalledTool {
            id: same.tool_id.clone(),
            name: shared.manifest.name,
        });
    }
    let id = uuid::Uuid::new_v4().to_string();
    bundle.write_to_dir(&tool_dir(files, &id)?)?;
    Ok(InstalledTool {
        id,
        name: shared.manifest.name,
    })
}

/// Replaces the tool's files with `bundle`'s, files it no longer has
/// included: the new folder is written beside the old one and swapped in.
pub fn save(files: &FileSystem, tool_id: &str, bundle: &ToolBundle) -> Result<(), ToolsError> {
    let dir = tool_dir(files, tool_id)?;
    let new = dir.with_extension("new");
    let old = dir.with_extension("old");
    let _ = fs::remove_dir_all(&new);
    let _ = fs::remove_dir_all(&old);
    bundle.write_to_dir(&new)?;
    fs::rename(&dir, &old)?;
    fs::rename(&new, &dir)?;
    fs::remove_dir_all(&old)?;
    Ok(())
}

pub fn load(files: &FileSystem, tool_id: &str) -> Result<Tool, ToolsError> {
    let dir = tool_dir(files, tool_id)?;
    if !dir.is_dir() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(ToolBundle::from_dir(&dir)?.tool()?)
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
    let network = loaded.get(tool_id)?.network_id().to_hex().to_string();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(template: &str, name: &str) -> ToolDraft {
        ToolDraft {
            template: template.to_string(),
            name: name.to_string(),
            purpose: String::new(),
        }
    }

    #[test]
    fn a_created_tool_is_a_named_copy_of_its_template() {
        let (_folder, files) = FileSystem::temporary();
        let created = create_from_template(&files, &draft("app", "Compra")).unwrap();

        let on_disk = load(&files, &created.id).unwrap();
        assert_eq!(on_disk.manifest.name, "Compra");
        assert!(on_disk.topic_types.contains_key("items"));
        assert!(on_disk.files().contains_key("AGENTS.md"));
    }

    #[test]
    fn every_template_can_be_created() {
        let (_folder, files) = FileSystem::temporary();
        for template in ["app", "game", "page"] {
            let created = create_from_template(&files, &draft(template, template)).unwrap();
            load(&files, &created.id).unwrap();
        }
    }

    #[test]
    fn a_shared_bundle_installs_once() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let original = create_from_template(&files, &draft("app", "Compra")).unwrap();
        let zip = loaded.get(&original.id).unwrap().bundle().to_zip().unwrap();

        let (_their_folder, their_files) = FileSystem::temporary();
        let their_loaded = LoadedTools::new(their_files.clone());
        let installed = install_zip(&their_files, &[], &zip).unwrap();
        assert_eq!(installed.name, "Compra");
        let recorded =
            Installation::of(&installed.id, &their_loaded.get(&installed.id).unwrap()).unwrap();
        let again = install_zip(&their_files, &[recorded], &zip).unwrap();
        assert_eq!(again, installed);
    }

    #[test]
    fn saving_replaces_the_files_including_removed_ones() {
        let (_folder, files) = FileSystem::temporary();
        let created = create_from_template(&files, &draft("app", "Compra")).unwrap();
        let mut bundle = load(&files, &created.id).unwrap().bundle();
        bundle.delete("AGENTS.md").unwrap();
        bundle.create("notes.txt", "hola").unwrap();
        save(&files, &created.id, &bundle).unwrap();
        assert_eq!(load(&files, &created.id).unwrap().bundle(), bundle);
    }

    #[test]
    fn an_unknown_template_is_refused() {
        let (_folder, files) = FileSystem::temporary();
        assert!(matches!(
            create_from_template(&files, &draft("spreadsheet", "x")),
            Err(ToolsError::UnknownTemplate(_))
        ));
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

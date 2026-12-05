use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use include_dir::{Dir, include_dir};
use serde::{Deserialize, Serialize};
use tool::{Manifest, ToolError, ToolFiles};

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
    ToolFiles(#[from] ToolError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// Installed tools as parsed from disk, so reading and writing their data
/// doesn't reload every file each time.
pub struct LoadedTools {
    files: FileSystem,
    by_id: Mutex<HashMap<String, Arc<ToolFiles>>>,
}

impl LoadedTools {
    pub fn new(files: FileSystem) -> Self {
        LoadedTools {
            files,
            by_id: Mutex::new(HashMap::new()),
        }
    }

    pub fn get(&self, tool_id: &str) -> Result<Arc<ToolFiles>, ToolsError> {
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
    }
}

/// ToolFiles ids come from the frontend and from URLs, and become folder names.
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

    let created = ToolFiles::from_files(tool_files)?;
    let id = uuid::Uuid::new_v4().to_string();
    created.write_to_dir(&tool_dir(files, &id)?)?;
    Ok(InstalledTool {
        id,
        name: created.manifest.name,
    })
}

/// Installs a tool someone shared. A tool already installed from the same
/// bundle is not installed twice.
pub fn install_bundle(
    files: &FileSystem,
    loaded: &LoadedTools,
    bundle: &[u8],
) -> Result<InstalledTool, ToolsError> {
    let shared = ToolFiles::from_bundle(bundle, MAX_UNPACKED_BYTES)?;
    let bundle_hash = tool::bundle_hash(bundle);
    for installed in list(files)? {
        if tool::bundle_hash(&loaded.get(&installed.id)?.to_bundle()?) == bundle_hash {
            return Ok(installed);
        }
    }
    let id = uuid::Uuid::new_v4().to_string();
    shared.write_to_dir(&tool_dir(files, &id)?)?;
    Ok(InstalledTool {
        id,
        name: shared.manifest.name,
    })
}

pub fn list(files: &FileSystem) -> Result<Vec<InstalledTool>, ToolsError> {
    let entries = match fs::read_dir(files.tools_dir()) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut tools = Vec::new();
    for entry in entries {
        let entry = entry?;
        let manifest: Manifest =
            serde_json::from_slice(&fs::read(entry.path().join(MANIFEST_PATH))?)?;
        tools.push((
            entry.metadata()?.created()?,
            InstalledTool {
                id: entry.file_name().to_string_lossy().into_owned(),
                name: manifest.name,
            },
        ));
    }
    tools.sort_by_key(|(created, _)| *created);
    Ok(tools.into_iter().map(|(_, tool)| tool).collect())
}

pub fn load(files: &FileSystem, tool_id: &str) -> Result<ToolFiles, ToolsError> {
    let dir = tool_dir(files, tool_id)?;
    if !dir.is_dir() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(ToolFiles::from_dir(&dir)?)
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
    tool_id: &str,
) -> Result<(), ToolsError> {
    let removed = loaded.get(tool_id)?;
    delete(files, tool_id)?;
    loaded.forget(tool_id);
    for other in list(files)? {
        if loaded.get(&other.id)?.network_id() == removed.network_id() {
            return Ok(());
        }
    }
    fs::remove_dir_all(files.network_dir(&removed.network_id().to_hex())?)?;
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

        let on_disk = ToolFiles::from_dir(&tool_dir(&files, &created.id).unwrap()).unwrap();
        assert_eq!(on_disk.manifest.name, "Compra");
        assert!(on_disk.topic_types.contains_key("items"));
        assert!(on_disk.files().contains_key("AGENTS.md"));
    }

    #[test]
    fn every_template_can_be_created() {
        let (_folder, files) = FileSystem::temporary();
        for template in ["app", "game", "page"] {
            create_from_template(&files, &draft(template, template)).unwrap();
        }
        assert_eq!(list(&files).unwrap().len(), 3);
    }

    #[test]
    fn a_shared_bundle_installs_once() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let original = create_from_template(&files, &draft("app", "Compra")).unwrap();
        let bundle = loaded.get(&original.id).unwrap().to_bundle().unwrap();

        let (_their_folder, their_files) = FileSystem::temporary();
        let their_loaded = LoadedTools::new(their_files.clone());
        let installed = install_bundle(&their_files, &their_loaded, &bundle).unwrap();
        assert_eq!(installed.name, "Compra");
        let again = install_bundle(&their_files, &their_loaded, &bundle).unwrap();
        assert_eq!(again, installed);
        assert_eq!(list(&their_files).unwrap().len(), 1);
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
    fn the_list_is_empty_before_any_tool_exists() {
        let (_folder, files) = FileSystem::temporary();
        assert_eq!(list(&files).unwrap(), Vec::new());
    }

    #[test]
    fn a_deleted_tool_leaves_the_list() {
        let (_folder, files) = FileSystem::temporary();
        let kept = create_from_template(&files, &draft("page", "Web")).unwrap();
        let deleted = create_from_template(&files, &draft("app", "Compra")).unwrap();
        delete(&files, &deleted.id).unwrap();
        assert_eq!(list(&files).unwrap(), vec![kept]);
    }

    #[test]
    fn a_tool_id_cannot_point_outside_the_tools_folder() {
        let (_folder, files) = FileSystem::temporary();
        assert!(matches!(
            delete(&files, "../profile.json"),
            Err(ToolsError::UnknownTool(_))
        ));
    }
}

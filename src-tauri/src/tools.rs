use std::{
    collections::HashMap,
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tool::{BundleError, Tool, ToolBundle, ToolError};

use crate::{
    app_node::{AppNode, AppNodeError, Installation, PersonalOp},
    blobs::Blobs,
    commands::CommandError,
    filesystem::FileSystem,
    open_tools::{DeliverEphemeral, OpenTools},
};
use tool_node::ToolNode;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledTool {
    pub id: String,
    pub name: String,
}

#[derive(thiserror::Error, Debug)]
pub enum ToolsError {
    #[error("{0} is not a tool on this device")]
    UnknownTool(String),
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
    #[error(transparent)]
    Node(#[from] AppNodeError),
}

/// The tools on this device: their folders, each compiled once, the zips they
/// were installed from, and the record of them in the personal space.
pub struct Tools {
    files: FileSystem,
    blobs: Blobs,
    node: Arc<AppNode>,
    open: OpenTools,
    compiled: Mutex<HashMap<String, Arc<Tool>>>,
    /// Counts tools whose files changed, so what shows them can look again.
    changes: watch::Sender<u64>,
}

impl Tools {
    pub fn new(
        files: FileSystem,
        blobs: Blobs,
        node: Arc<AppNode>,
        deliver_ephemeral: DeliverEphemeral,
    ) -> Self {
        Tools {
            files,
            blobs,
            node,
            open: OpenTools::new(deliver_ephemeral),
            compiled: Mutex::default(),
            changes: watch::Sender::default(),
        }
    }

    pub async fn get(&self, tool_id: &str) -> Result<Arc<Tool>, ToolsError> {
        if let Some(tool) = locked(&self.compiled).get(tool_id) {
            return Ok(tool.clone());
        }
        // Compiling a tool plays its scenarios: off the async threads, and
        // without holding up every other tool meanwhile.
        let files = self.files.clone();
        let id = tool_id.to_string();
        let tool = Arc::new(off_the_runtime(move || load(&files, &id)).await?);
        locked(&self.compiled).insert(tool_id.to_string(), tool.clone());
        Ok(tool)
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// The installed tools, each with its current name; one whose files no
    /// longer compile is left out.
    pub async fn installed(&self) -> Vec<InstalledTool> {
        let installations = self.recorded();
        let mut tools = Vec::new();
        for installation in &installations {
            if let Ok(tool) = self.get(&installation.tool_id).await {
                tools.push(InstalledTool {
                    id: installation.tool_id.clone(),
                    name: tool.manifest.name.clone(),
                });
            }
        }
        tools
    }

    /// A tool already installed from the same files is not installed twice.
    pub async fn install(&self, tool: Tool) -> Result<InstalledTool, ToolsError> {
        let (zip, written) = write(&self.files, &self.recorded(), &tool)?;
        self.node.record_installed(&written.id, &tool).await?;
        locked(&self.compiled).insert(written.id.clone(), Arc::new(tool));
        // Kept once installed, so sharing it hands on the same zip by the same
        // hash.
        self.blobs.put(&zip).await?;
        Ok(written)
    }

    /// Removes the tool from this device. Tools that only look different share
    /// their data, so the data goes with the last of them, and so does the zip
    /// with the last tool installed from it.
    pub async fn uninstall(&self, tool_id: &str) -> Result<(), ToolsError> {
        self.open.close_now(tool_id).await;
        let installed = self.recorded();
        // As recorded, so a tool whose files no longer compile can still go.
        let removed = installed
            .iter()
            .find(|tool| tool.tool_id == tool_id)
            .cloned()
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        let others: Vec<&Installation> = installed
            .iter()
            .filter(|other| other.tool_id != tool_id)
            .collect();
        fs::remove_dir_all(tool_dir(&self.files, tool_id)?)?;
        locked(&self.compiled).remove(tool_id);
        self.changes.send_modify(|count| *count += 1);
        if !others
            .iter()
            .any(|other| other.network_id == removed.network_id)
        {
            fs::remove_dir_all(self.files.network_dir(&removed.network_id)?)?;
        }
        self.node
            .publish(PersonalOp::ToolRemoved {
                tool_id: tool_id.to_string(),
            })
            .await?;
        if !others
            .iter()
            .any(|other| other.bundle_hash == removed.bundle_hash)
        {
            self.blobs.forget(&removed.bundle_hash).await?;
        }
        Ok(())
    }

    /// The zip the tool was installed from, to share it as it came.
    pub async fn zip(&self, tool_id: &str) -> Result<Vec<u8>, ToolsError> {
        let installation = self
            .recorded()
            .into_iter()
            .find(|tool| tool.tool_id == tool_id)
            .ok_or_else(|| ToolsError::UnknownTool(tool_id.to_string()))?;
        self.blobs
            .read(&installation.bundle_hash)
            .await
            .ok_or(ToolsError::NoZip)
    }

    /// Starts the network of the tool's data; it runs until the tool is
    /// closed.
    pub async fn open(&self, tool_id: &str) -> Result<Arc<ToolNode>, CommandError> {
        let tool = self.get(tool_id).await?;
        self.open.open(&self.files, tool, tool_id).await
    }

    pub async fn node(&self, tool_id: &str) -> Result<Arc<ToolNode>, CommandError> {
        self.open.node(tool_id).await
    }

    pub async fn close(&self, tool_id: &str) {
        self.open.close(tool_id).await;
    }

    /// The installed tool with the same files as `tool`, if any.
    pub fn installed_as(&self, tool: &Tool) -> Result<Option<InstalledTool>, ToolsError> {
        installed_as(&self.recorded(), tool)
    }

    fn recorded(&self) -> Vec<Installation> {
        self.node.personal().borrow().tools.clone()
    }

    #[cfg(test)]
    pub(crate) fn forget(&self, tool_id: &str) {
        locked(&self.compiled).remove(tool_id);
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ToolsError> + Send + 'static,
) -> Result<T, ToolsError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ToolsError::Io(io::Error::other(error)))?
}

/// Tool ids come from the frontend and from URLs, and become folder names.
pub fn tool_dir(files: &FileSystem, tool_id: &str) -> Result<PathBuf, ToolsError> {
    if uuid::Uuid::parse_str(tool_id).is_err() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(files.tools_dir().join(tool_id))
}

fn installed_as(
    installed: &[Installation],
    tool: &Tool,
) -> Result<Option<InstalledTool>, ToolsError> {
    let hash = blake3::hash(&tool.bundle().to_zip()?).to_hex().to_string();
    Ok(installed
        .iter()
        .find(|installation| installation.bundle_hash == hash)
        .map(|same| InstalledTool {
            id: same.tool_id.clone(),
            name: tool.manifest.name.clone(),
        }))
}

/// Writes the tool's files into a folder of its own, unless the same files
/// are installed already; gives the zip they make, the same whatever zip
/// they came in.
fn write(
    files: &FileSystem,
    installed: &[Installation],
    tool: &Tool,
) -> Result<(Vec<u8>, InstalledTool), ToolsError> {
    let bundle = tool.bundle();
    let zip = bundle.to_zip()?;
    if let Some(same) = installed_as(installed, tool)? {
        return Ok((zip, same));
    }
    let id = uuid::Uuid::new_v4().to_string();
    bundle.write_to_dir(&tool_dir(files, &id)?)?;
    let name = tool.manifest.name.clone();
    Ok((zip, InstalledTool { id, name }))
}

fn load(files: &FileSystem, tool_id: &str) -> Result<Tool, ToolsError> {
    let dir = tool_dir(files, tool_id)?;
    if !dir.is_dir() {
        return Err(ToolsError::UnknownTool(tool_id.to_string()));
    }
    Ok(ToolBundle::from_dir(&dir)?.compile()?)
}

#[cfg(test)]
fn install_zip(
    files: &FileSystem,
    installed: &[Installation],
    zip: &[u8],
) -> Result<InstalledTool, ToolsError> {
    let tool = ToolBundle::from_zip(zip, 1 << 30)?.compile()?;
    Ok(write(files, installed, &tool)?.1)
}

#[cfg(test)]
pub(crate) async fn tools_for_tests(files: &FileSystem) -> (tempfile::TempDir, Tools) {
    let folder = tempfile::tempdir().unwrap();
    let blobs = Blobs::open(&folder.path().join("blobs")).await.unwrap();
    let node = AppNode::open(p2panda::Credentials::generate(), folder.path())
        .await
        .unwrap();
    (
        folder,
        Tools::new(files.clone(), blobs, Arc::new(node), Arc::new(|_, _| {})),
    )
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
        let (_blobs, tools) = tools_for_tests(&files).await;
        let original = installed_for_tests(&files, "Compra");
        let zip = tools
            .get(&original.id)
            .await
            .unwrap()
            .bundle()
            .to_zip()
            .unwrap();

        let (_their_folder, their_files) = FileSystem::temporary();
        let (_their_blobs, their_tools) = tools_for_tests(&their_files).await;
        let installed = install_zip(&their_files, &[], &zip).unwrap();
        assert_eq!(installed.name, "Compra");
        let recorded = Installation::of(
            &installed.id,
            &their_tools.get(&installed.id).await.unwrap(),
        )
        .unwrap();
        let again = install_zip(&their_files, &[recorded], &zip).unwrap();
        assert_eq!(again, installed);
    }

    #[tokio::test]
    async fn a_broken_tool_is_refused_with_what_is_wrong() {
        let (_folder, files) = FileSystem::temporary();
        let (_blobs, tools) = tools_for_tests(&files).await;
        let sound = installed_for_tests(&files, "Compra");
        let mut bundle = tools.get(&sound.id).await.unwrap().bundle();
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
        let mut wrong_name = tools.get(&sound.id).await.unwrap().bundle();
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
        let (_blobs, tools) = tools_for_tests(&files).await;
        let sound = installed_for_tests(&files, "Compra");
        let mut bundle = tools.get(&sound.id).await.unwrap().bundle();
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

    #[tokio::test(flavor = "multi_thread")]
    async fn an_installed_tool_is_listed_with_its_current_name() {
        let (_folder, files) = FileSystem::temporary();
        let (_tools_folder, tools) = tools_for_tests(&files).await;
        let compra = installed_for_tests(&files, "Compra");
        let tool = tools.get(&compra.id).await.unwrap();
        let (_their_folder, their_files) = FileSystem::temporary();
        let (_their_tools_folder, their_tools) = tools_for_tests(&their_files).await;
        let installed = their_tools.install((*tool).clone()).await.unwrap();
        // The personal space takes the record in the background.
        let mut names = Vec::new();
        for _ in 0..50 {
            names = their_tools.installed().await;
            if !names.is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert_eq!(names[0].name, "Compra");

        let manifest = tool_dir(&their_files, &installed.id)
            .unwrap()
            .join("manifest.json");
        std::fs::write(&manifest, r#"{ "name": "Mercat", "icon": "icon.svg" }"#).unwrap();
        their_tools.forget(&installed.id);
        assert_eq!(their_tools.installed().await[0].name, "Mercat");
    }

    #[test]
    fn a_tool_id_cannot_point_outside_the_tools_folder() {
        let (_folder, files) = FileSystem::temporary();
        assert!(matches!(
            tool_dir(&files, "../credentials.json"),
            Err(ToolsError::UnknownTool(_))
        ));
    }
}

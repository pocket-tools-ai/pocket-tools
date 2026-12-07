use std::{collections::HashMap, fs, io, path::PathBuf, sync::Mutex};

use sandbox::Sandbox;
use schema::{SchemaError, SchemaValidator};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tool::{BundleError, OpRules, Tool, ToolBundle, ToolError};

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
    #[error("this is not a working tool: {}", .0.join("; "))]
    Broken(Vec<String>),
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
    zip_hash: String,
}

impl PendingInstall {
    pub fn check(
        zip: &[u8],
        validator: &dyn SchemaValidator,
        sandbox: &dyn Sandbox,
    ) -> Result<Self, ToolsError> {
        let bundle = ToolBundle::from_zip(zip, MAX_UNPACKED_BYTES)?;
        let tool = bundle.tool()?;
        let problems = check(&tool, validator, sandbox);
        if !problems.is_empty() {
            return Err(ToolsError::Broken(problems));
        }
        Ok(Self {
            bundle,
            tool,
            zip_hash: blake3::hash(zip).to_hex().to_string(),
        })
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
    validator: &dyn SchemaValidator,
    sandbox: &dyn Sandbox,
) -> Result<InstalledTool, ToolsError> {
    PendingInstall::check(zip, validator, sandbox)?.install(files, installed)
}

/// Everything that would stop the tool from judging its operations: schemas
/// that don't compile, scripts that don't load or don't export their
/// function. Empty when the tool is sound.
fn check(tool: &Tool, validator: &dyn SchemaValidator, sandbox: &dyn Sandbox) -> Vec<String> {
    let mut problems = Vec::new();
    for (topic_type, topic) in &tool.topic_types {
        for (message_type, schema) in &topic.ephemeral_schemas {
            if let Err(SchemaError::InvalidSchema(reason)) = validator.check(schema, &json!({})) {
                problems.push(format!(
                    "topics/{topic_type}/ephemeral/{message_type}/schema.json: {reason}"
                ));
            }
        }
        for (op_type, declared) in &topic.op_types {
            let folder = format!("topics/{topic_type}/ops/{op_type}");
            if let OpRules::DefinedByTool {
                schema,
                validate_source,
            } = &declared.rules
            {
                if let Err(SchemaError::InvalidSchema(reason)) = validator.check(schema, &json!({}))
                {
                    problems.push(format!("{folder}/schema.json: {reason}"));
                }
                problems.extend(syntax_problem(
                    sandbox,
                    &folder,
                    "validate",
                    validate_source,
                ));
            }
            if let Some(notify_source) = &declared.notify_source {
                problems.extend(syntax_problem(sandbox, &folder, "notify", notify_source));
            }
        }
    }
    problems
}

/// Whether the file is JavaScript that exports the function, which is all
/// the app can know of a rule before it judges real operations.
fn syntax_problem(
    sandbox: &dyn Sandbox,
    folder: &str,
    function: &str,
    source: &str,
) -> Option<String> {
    let limits = sandbox::Limits {
        steps: 100,
        memory_bytes: 16 * 1024 * 1024,
    };
    let problem = sandbox.exports(source, function, limits).err()?;
    Some(format!("{folder}/{function}.js {problem}"))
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
    install_zip(
        files,
        &[],
        &bundle.to_zip().unwrap(),
        &schema::JsonSchemaValidator::default(),
        &sandbox::QuickJsSandbox::default(),
    )
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_bundle_installs_once() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let original = installed_for_tests(&files, "Compra");
        let zip = loaded.get(&original.id).unwrap().bundle().to_zip().unwrap();

        let (_their_folder, their_files) = FileSystem::temporary();
        let their_loaded = LoadedTools::new(their_files.clone());
        let validator = schema::JsonSchemaValidator::default();
        let sandbox = sandbox::QuickJsSandbox::default();
        let installed = install_zip(&their_files, &[], &zip, &validator, &sandbox).unwrap();
        assert_eq!(installed.name, "Compra");
        let recorded =
            Installation::of(&installed.id, &their_loaded.get(&installed.id).unwrap()).unwrap();
        let again = install_zip(&their_files, &[recorded], &zip, &validator, &sandbox).unwrap();
        assert_eq!(again, installed);
    }

    #[test]
    fn a_broken_tool_is_refused_with_what_is_wrong() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let sound = installed_for_tests(&files, "Compra");
        let mut bundle = loaded.get(&sound.id).unwrap().bundle();
        bundle
            .edit(
                "topics/items/ops/add-item/validate.js",
                "export function validate(op)",
                "export function validate(op",
            )
            .unwrap();
        let refused = install_zip(
            &files,
            &[],
            &bundle.to_zip().unwrap(),
            &schema::JsonSchemaValidator::default(),
            &sandbox::QuickJsSandbox::default(),
        );
        assert!(
            matches!(&refused, Err(ToolsError::Broken(problems))
                if problems[0].starts_with("topics/items/ops/add-item/validate.js")),
            "{refused:?}"
        );
        let mut wrong_name = loaded.get(&sound.id).unwrap().bundle();
        wrong_name
            .edit(
                "topics/items/ops/add-item/validate.js",
                "export function validate(op)",
                "export function check(op)",
            )
            .unwrap();
        let refused = install_zip(
            &files,
            &[],
            &wrong_name.to_zip().unwrap(),
            &schema::JsonSchemaValidator::default(),
            &sandbox::QuickJsSandbox::default(),
        );
        assert!(
            matches!(&refused, Err(ToolsError::Broken(problems))
                if problems[0].ends_with("does not export a function called validate")),
            "{refused:?}"
        );
        let not_a_tool = install_zip(
            &files,
            &[],
            b"not a zip",
            &schema::JsonSchemaValidator::default(),
            &sandbox::QuickJsSandbox::default(),
        );
        assert!(not_a_tool.is_err());
    }

    #[test]
    fn rules_that_look_up_other_operations_install() {
        let (_folder, files) = FileSystem::temporary();
        let loaded = LoadedTools::new(files.clone());
        let sound = installed_for_tests(&files, "Compra");
        let mut bundle = loaded.get(&sound.id).unwrap().bundle();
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
        let installed = install_zip(
            &files,
            &[],
            &bundle.to_zip().unwrap(),
            &schema::JsonSchemaValidator::default(),
            &sandbox::QuickJsSandbox::default(),
        );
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

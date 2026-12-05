use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use sandbox::{NoLookups, Sandbox, SandboxError};
use schema::{SchemaError, SchemaValidator};
use serde_json::{Map, json};
use tool::{OpRules, Tool, is_plain_relative_path};

/// Larger files are libraries nobody should read or rewrite line by line.
const MAX_READABLE_BYTES: u64 = 100 * 1024;

#[derive(thiserror::Error, Debug)]
pub enum FilesError {
    #[error("{0} is not a path inside the tool")]
    OutsideTheTool(String),
    #[error("{0} does not exist")]
    Missing(String),
    #[error("{0} already exists")]
    AlreadyExists(String),
    #[error("{0} is too large to read: it is a library, leave it as it is")]
    TooLarge(String),
    #[error("{0} is not text")]
    NotText(String),
    #[error("the text to replace does not appear in {0}")]
    NothingToReplace(String),
    #[error(
        "the text to replace appears {count} times in {path}: include more of what surrounds it"
    )]
    AmbiguousReplace { path: String, count: usize },
    #[error(transparent)]
    Io(#[from] io::Error),
}

pub struct ListedFile {
    pub path: String,
    pub bytes: u64,
}

/// One tool's folder, as the coding agent is allowed to touch it.
pub struct ToolFiles {
    dir: PathBuf,
    schema_validator: Arc<dyn SchemaValidator + Send + Sync>,
    sandbox: Arc<dyn Sandbox + Send + Sync>,
}

impl ToolFiles {
    pub fn new(
        dir: PathBuf,
        schema_validator: Arc<dyn SchemaValidator + Send + Sync>,
        sandbox: Arc<dyn Sandbox + Send + Sync>,
    ) -> Self {
        ToolFiles {
            dir,
            schema_validator,
            sandbox,
        }
    }

    pub fn list(&self) -> Result<Vec<ListedFile>, FilesError> {
        let mut files = Vec::new();
        collect_files(&self.dir, &self.dir, &mut files)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    pub fn read(&self, path: &str) -> Result<String, FilesError> {
        let file = self.existing(path)?;
        if fs::metadata(&file)?.len() > MAX_READABLE_BYTES {
            return Err(FilesError::TooLarge(path.to_string()));
        }
        String::from_utf8(fs::read(file)?).map_err(|_| FilesError::NotText(path.to_string()))
    }

    pub fn create(&self, path: &str, contents: &str) -> Result<(), FilesError> {
        let file = self.inside(path)?;
        if file.exists() {
            return Err(FilesError::AlreadyExists(path.to_string()));
        }
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        Ok(fs::write(file, contents)?)
    }

    /// Replaces the one place where `old` appears, so an edit can never land
    /// somewhere its author did not look at.
    pub fn edit(&self, path: &str, old: &str, new: &str) -> Result<(), FilesError> {
        let contents = self.read(path)?;
        match contents.matches(old).count() {
            0 => Err(FilesError::NothingToReplace(path.to_string())),
            1 => Ok(fs::write(
                self.inside(path)?,
                contents.replacen(old, new, 1),
            )?),
            count => Err(FilesError::AmbiguousReplace {
                path: path.to_string(),
                count,
            }),
        }
    }

    pub fn delete(&self, path: &str) -> Result<(), FilesError> {
        Ok(fs::remove_file(self.existing(path)?)?)
    }

    /// Everything that would stop the tool from loading or from judging its
    /// operations. Empty when the tool is sound.
    pub fn check(&self) -> Vec<String> {
        let tool = match Tool::from_dir(&self.dir) {
            Ok(tool) => tool,
            Err(error) => return vec![error.to_string()],
        };
        let mut problems = Vec::new();
        for (topic_type, topic) in &tool.topic_types {
            for (op_type, declared) in &topic.op_types {
                let folder = format!("topics/{topic_type}/ops/{op_type}");
                if let OpRules::DefinedByTool {
                    schema,
                    validate_source,
                } = &declared.rules
                {
                    if let Err(SchemaError::InvalidSchema(reason)) =
                        self.schema_validator.check(schema, &json!({}))
                    {
                        problems.push(format!("{folder}/schema.json: {reason}"));
                    }
                    problems.extend(self.syntax_problem(&folder, "validate", validate_source));
                }
                if let Some(notify_source) = &declared.notify_source {
                    problems.extend(self.syntax_problem(&folder, "notify", notify_source));
                }
            }
        }
        problems
    }

    /// Calls the function with an empty operation: what it returns or throws
    /// does not matter here, only whether the file is JavaScript that exports it.
    fn syntax_problem(&self, folder: &str, function: &str, source: &str) -> Option<String> {
        let called = self.sandbox.call(
            source,
            function,
            &json!({ "payload": {}, "deps": [] }),
            &Map::new(),
            &NoLookups,
            sandbox::Limits {
                steps: 100,
                memory_bytes: 16 * 1024 * 1024,
            },
        );
        match called {
            Err(SandboxError::InvalidSource(reason)) => {
                Some(format!("{folder}/{function}.js: {reason}"))
            }
            Err(SandboxError::Threw(reason)) if reason.contains("into") => Some(format!(
                "{folder}/{function}.js does not export a function called {function}"
            )),
            _ => None,
        }
    }

    fn inside(&self, path: &str) -> Result<PathBuf, FilesError> {
        if is_plain_relative_path(path) {
            Ok(self.dir.join(path))
        } else {
            Err(FilesError::OutsideTheTool(path.to_string()))
        }
    }

    fn existing(&self, path: &str) -> Result<PathBuf, FilesError> {
        let file = self.inside(path)?;
        if file.is_file() {
            Ok(file)
        } else {
            Err(FilesError::Missing(path.to_string()))
        }
    }
}

fn collect_files(root: &Path, dir: &Path, files: &mut Vec<ListedFile>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, files)?;
            continue;
        }
        let relative = path.strip_prefix(root).expect("walked from root");
        let parts: Vec<_> = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        files.push(ListedFile {
            path: parts.join("/"),
            bytes: entry.metadata()?.len(),
        });
    }
    Ok(())
}

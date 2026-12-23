mod io;
pub(crate) mod layout;
pub(crate) mod lineage;
pub(crate) mod parts;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Tool, ToolError, compile};

/// A tool's files as written: what is shared as a zip and kept in a folder.
/// `compile()` reads what they mean.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolBundle {
    files: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub icon: String,
}

#[derive(thiserror::Error, Debug)]
pub enum BundleError {
    #[error("{0} is not a path inside the tool")]
    OutsideTheTool(String),
    #[error("{0} is the name of one of a tool's folders, and here it is a file")]
    NamedAsAFolder(String),
    #[error("the zip unpacks to more than {0} bytes")]
    TooLarge(u64),
    #[error("the zip is not readable: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl ToolBundle {
    pub fn new(files: BTreeMap<String, Vec<u8>>) -> Result<Self, BundleError> {
        if let Some(outside) = files
            .keys()
            .find(|path| !layout::is_plain_relative_path(path))
        {
            return Err(BundleError::OutsideTheTool(outside.clone()));
        }
        if let Some(named) = files.keys().find(|path| parts::is_a_collection(path)) {
            return Err(BundleError::NamedAsAFolder(named.clone()));
        }
        Ok(ToolBundle { files })
    }

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// One of the files the tool's page is made of, by its path there: all
    /// its frame can load.
    pub fn ui_file(&self, path: &str) -> Option<&Vec<u8>> {
        self.files.get(&format!("{}{path}", layout::UI_DIR))
    }

    /// The tool these files make, once its schemas and scripts compile;
    /// otherwise every problem found.
    pub fn compile(self) -> Result<Tool, ToolError> {
        compile::compile(self)
    }
}

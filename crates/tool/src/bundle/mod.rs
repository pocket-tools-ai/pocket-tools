mod io;
pub(crate) mod layout;
pub(crate) mod lineage;

use std::collections::BTreeMap;

use iroh_blobs::format::collection::Collection;
use serde::{Deserialize, Serialize};

use crate::{BundleHash, Problem, RulesHash, Tool, ToolError, compile};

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
        Ok(ToolBundle { files })
    }

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// One of the files the tool's page is made of, by its path there: all
    /// its frame can load.
    pub fn ui_file(&self, path: &str) -> Option<&Vec<u8>> {
        self.files.get(&layout::ui_path(path))
    }

    /// The manifest as it is written: a compiled tool has it checked.
    pub fn manifest(&self) -> Result<Manifest, Problem> {
        layout::parse_json(&self.files, layout::MANIFEST_PATH)
            .map_err(|kind| Problem::new(layout::MANIFEST_PATH, kind))
    }

    /// What the tool means its rules to accept and refuse, if it says.
    pub fn scenarios(&self) -> Option<&Vec<u8>> {
        self.files.get(layout::SCENARIOS_PATH)
    }

    /// The tool these files make, once its schemas and scripts compile;
    /// otherwise every problem found.
    pub fn compile(self) -> Result<Tool, ToolError> {
        compile::compile(self)
    }

    /// Names these files: the hash of the iroh-blobs collection they make,
    /// each file a blob, as a device's blob store keeps them.
    pub fn hash(&self) -> BundleHash {
        let collection: Collection = self
            .files
            .iter()
            .map(|(path, contents)| (path.clone(), iroh_blobs::Hash::new(contents)))
            .collect();
        let root = collection
            .to_blobs()
            .last()
            .expect("a collection always has its root");
        BundleHash::from(*iroh_blobs::Hash::new(&root).as_bytes())
    }

    /// Names its rules alone: the same however else the tool changes.
    pub fn rules_hash(&self) -> RulesHash {
        layout::rules_hash(&layout::rules_files(&self.files))
    }
}

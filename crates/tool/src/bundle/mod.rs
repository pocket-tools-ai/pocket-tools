mod io;
pub(crate) mod layout;
pub(crate) mod lineage;

use std::collections::BTreeMap;

use iroh_blobs::format::collection::Collection;
use serde::{Deserialize, Serialize};

use crate::{BundleHash, Tool, ToolError, compile};

/// Larger files are libraries nobody should read or rewrite line by line.
const MAX_READABLE_BYTES: usize = 100 * 1024;

/// A tool's files as written: what is shared as a zip, kept in a folder, and
/// changed by the coding agent. `tool()` reads what they mean.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolBundle {
    files: BTreeMap<String, Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub icon: String,
}

/// Why a tool's files could not be read, written or changed.
#[derive(thiserror::Error, Debug)]
pub enum BundleError {
    #[error("{0} is not a path inside the tool")]
    OutsideTheTool(String),
    #[error("{0} does not exist")]
    Missing(String),
    #[error("{0} is too large to read: it is a library, leave it as it is")]
    TooLargeToRead(String),
    #[error("{0} is not text")]
    NotText(String),
    #[error("the text to replace does not appear in {0}")]
    NothingToReplace(String),
    #[error(
        "the text to replace appears {count} times in {path}: include more of what surrounds it"
    )]
    AmbiguousReplace { path: String, count: usize },
    #[error("the zip unpacks to more than {0} bytes")]
    TooLarge(u64),
    #[error("the zip is not readable: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl ToolBundle {
    pub fn new(files: BTreeMap<String, Vec<u8>>) -> Result<Self, BundleError> {
        for path in files.keys() {
            inside(path)?;
        }
        Ok(ToolBundle { files })
    }

    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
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

    pub fn read(&self, path: &str) -> Result<String, BundleError> {
        let contents = self.existing(path)?;
        if contents.len() > MAX_READABLE_BYTES {
            return Err(BundleError::TooLargeToRead(path.to_string()));
        }
        String::from_utf8(contents.clone()).map_err(|_| BundleError::NotText(path.to_string()))
    }

    /// Writes the file, whether it is new or replaces one.
    pub fn write(&mut self, path: &str, contents: &str) -> Result<(), BundleError> {
        inside(path)?;
        self.files
            .insert(path.to_string(), contents.as_bytes().to_vec());
        Ok(())
    }

    /// Replaces the one place where `old` appears, so an edit can never land
    /// somewhere its author did not look at.
    pub fn edit(&mut self, path: &str, old: &str, new: &str) -> Result<(), BundleError> {
        let contents = self.read(path)?;
        match contents.matches(old).count() {
            0 => Err(BundleError::NothingToReplace(path.to_string())),
            1 => {
                self.files.insert(
                    path.to_string(),
                    contents.replacen(old, new, 1).into_bytes(),
                );
                Ok(())
            }
            count => Err(BundleError::AmbiguousReplace {
                path: path.to_string(),
                count,
            }),
        }
    }

    pub fn delete(&mut self, path: &str) -> Result<(), BundleError> {
        self.existing(path)?;
        self.files.remove(path);
        Ok(())
    }

    fn existing(&self, path: &str) -> Result<&Vec<u8>, BundleError> {
        inside(path)?;
        self.files
            .get(path)
            .ok_or_else(|| BundleError::Missing(path.to_string()))
    }
}

fn inside(path: &str) -> Result<(), BundleError> {
    if layout::is_plain_relative_path(path) {
        Ok(())
    } else {
        Err(BundleError::OutsideTheTool(path.to_string()))
    }
}

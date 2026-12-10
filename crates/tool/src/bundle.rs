use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{BundleError, Tool, ToolError, compile, layout};

/// Larger files are libraries nobody should read or rewrite line by line.
const MAX_READABLE_BYTES: usize = 100 * 1024;

/// A tool's files as written: what is shared as a zip, kept in a folder, and
/// changed by the coding agent. `tool()` reads what they mean.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolBundle {
    files: BTreeMap<String, Vec<u8>>,
}

pub struct ListedFile {
    pub path: String,
    pub bytes: u64,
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

    /// The tool these files make, once its schemas and scripts compile and its
    /// `scenarios.json` holds; otherwise every problem found.
    pub fn compile(self) -> Result<Tool, ToolError> {
        compile::compile(self.files)
    }

    /// The same files as a tool `author` makes now: what turns a bundle that
    /// is nobody's yet into the one a tool begins as, by writing its origin.
    /// `nonce` tells it apart from another the same author makes with the
    /// same rules.
    pub fn made_by(self, author: &str, nonce: &str) -> Self {
        self.with_origin(author, nonce, None)
    }

    /// These files as a tool of `author`'s own, cloned from `original`: a
    /// new origin that points back at it, and none of its past, since a
    /// clone's data starts empty.
    pub fn cloned_by(mut self, original: &Tool, author: &str, nonce: &str) -> Self {
        self.files
            .retain(|path, _| !path.starts_with(layout::HISTORY_DIR));
        let cloned_from = original.network_id().to_hex().to_string();
        self.with_origin(author, nonce, Some(&cloned_from))
    }

    fn with_origin(mut self, author: &str, nonce: &str, cloned_from: Option<&str>) -> Self {
        let rules = layout::rules_hash(&self.files).to_hex().to_string();
        let mut origin = serde_json::json!({ "author": author, "nonce": nonce, "rules": rules });
        if let Some(cloned_from) = cloned_from {
            origin["clonedFrom"] = cloned_from.into();
        }
        self.files.insert(
            layout::ORIGIN_PATH.to_string(),
            format!("{origin:#}\n").into_bytes(),
        );
        self
    }

    /// These files as the version of the tool that comes after `previous`:
    /// the same origin, byte for byte, whatever these files said, and every
    /// earlier rule set kept under `history/`, `previous`'s own too if these
    /// files change the rules. Whatever these files had under `history/` is
    /// replaced: the past is not theirs to write.
    pub fn as_version_after(mut self, previous: &Tool) -> Self {
        self.files
            .retain(|path, _| !path.starts_with(layout::HISTORY_DIR));
        match previous.files().get(layout::ORIGIN_PATH) {
            Some(origin) => self
                .files
                .insert(layout::ORIGIN_PATH.to_string(), origin.clone()),
            None => self.files.remove(layout::ORIGIN_PATH),
        };
        let rules = layout::rules_hash(&self.files).to_hex().to_string();
        let previous_rules = previous.rules_hash().to_string();
        for (path, contents) in previous.files() {
            if path.starts_with(layout::HISTORY_DIR) {
                self.files.insert(path.clone(), contents.clone());
            } else if path.starts_with(layout::TOPICS_DIR) && rules != previous_rules {
                self.files.insert(
                    format!("{}{previous_rules}/{path}", layout::HISTORY_DIR),
                    contents.clone(),
                );
            }
        }
        self
    }

    pub fn from_dir(dir: &Path) -> Result<Self, BundleError> {
        let mut files = BTreeMap::new();
        collect_dir_files(dir, dir, &mut files)?;
        Self::new(files)
    }

    /// One file of the tool written to `dir`, without reading the rest.
    pub fn read_file_in(dir: &Path, path: &str) -> Result<Vec<u8>, BundleError> {
        inside(path)?;
        Ok(std::fs::read(dir.join(path))?)
    }

    pub fn write_to_dir(&self, dir: &Path) -> Result<(), BundleError> {
        for (path, contents) in &self.files {
            let target = dir.join(path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(target, contents)?;
        }
        Ok(())
    }

    /// Refuses zips that unpack to more than `max_unpacked_bytes`, so a
    /// stranger's link can't fill the device.
    pub fn from_zip(zip: &[u8], max_unpacked_bytes: u64) -> Result<Self, BundleError> {
        let mut archive = ZipArchive::new(Cursor::new(zip))?;
        let mut files = BTreeMap::new();
        let mut bytes_left = max_unpacked_bytes;
        for index in 0..archive.len() {
            let entry = archive.by_index(index)?;
            if entry.is_dir() {
                continue;
            }
            let path = entry.name()?.into_owned();
            let mut contents = Vec::new();
            entry.take(bytes_left + 1).read_to_end(&mut contents)?;
            bytes_left = bytes_left
                .checked_sub(contents.len() as u64)
                .ok_or(BundleError::TooLarge(max_unpacked_bytes))?;
            files.insert(path, contents);
        }
        Self::new(files)
    }

    /// The hash of the zip, which names these files whatever zip they came in.
    pub fn hash(&self) -> Result<String, BundleError> {
        Ok(blake3::hash(&self.to_zip()?).to_hex().to_string())
    }

    /// The same files always give the same zip, so its hash names the tool.
    pub fn to_zip(&self) -> Result<Vec<u8>, BundleError> {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(DateTime::DEFAULT)
            .unix_permissions(0o644);
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (path, contents) in &self.files {
            writer.start_file(path, options)?;
            writer.write_all(contents)?;
        }
        Ok(writer.finish()?.into_inner())
    }

    pub fn list(&self) -> Vec<ListedFile> {
        self.files
            .iter()
            .map(|(path, contents)| ListedFile {
                path: path.clone(),
                bytes: contents.len() as u64,
            })
            .collect()
    }

    pub fn read(&self, path: &str) -> Result<String, BundleError> {
        let contents = self.existing(path)?;
        if contents.len() > MAX_READABLE_BYTES {
            return Err(BundleError::TooLargeToRead(path.to_string()));
        }
        String::from_utf8(contents.clone()).map_err(|_| BundleError::NotText(path.to_string()))
    }

    pub fn create(&mut self, path: &str, contents: &str) -> Result<(), BundleError> {
        inside(path)?;
        if self.files.contains_key(path) {
            return Err(BundleError::AlreadyExists(path.to_string()));
        }
        self.files
            .insert(path.to_string(), contents.as_bytes().to_vec());
        Ok(())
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

fn collect_dir_files(
    root: &Path,
    dir: &Path,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), BundleError> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_dir_files(root, &path, files)?;
            continue;
        }
        let relative = path.strip_prefix(root).expect("walked from root");
        let parts: Vec<String> = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        files.insert(parts.join("/"), fs::read(&path)?);
    }
    Ok(())
}

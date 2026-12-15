use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{BundleError, ToolBundle, inside};

impl ToolBundle {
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

    /// The files as a `.tool` file, to carry them outside the app.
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

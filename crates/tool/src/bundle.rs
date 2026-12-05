use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
};

use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{ToolError, ToolFiles};

pub fn bundle_hash(bundle: &[u8]) -> blake3::Hash {
    blake3::hash(bundle)
}

impl ToolFiles {
    /// `max_unpacked_bytes` bounds what a bundle from a stranger's link can
    /// make this device allocate.
    pub fn from_bundle(bundle: &[u8], max_unpacked_bytes: u64) -> Result<Self, ToolError> {
        let mut archive = ZipArchive::new(Cursor::new(bundle))?;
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
                .ok_or(ToolError::TooLarge(max_unpacked_bytes))?;
            files.insert(path, contents);
        }
        Self::from_files(files)
    }

    /// The same files always give the same bytes, so two people who make the
    /// same tool share one link.
    pub fn to_bundle(&self) -> Result<Vec<u8>, ToolError> {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(DateTime::DEFAULT)
            .unix_permissions(0o644);
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (path, contents) in self.files() {
            writer.start_file(path, options)?;
            writer.write_all(contents)?;
        }
        Ok(writer.finish()?.into_inner())
    }
}

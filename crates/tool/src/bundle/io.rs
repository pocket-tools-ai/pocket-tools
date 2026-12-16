use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
};

use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{BundleError, ToolBundle};

impl ToolBundle {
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

use std::{io::Read, path::Path};

use tool::ToolBundle;

use tauri::{AppHandle, Url};
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};

use crate::links::MAX_ZIP_BYTES;

pub const EXTENSION: &str = "tool";
/// So a stranger's file can't fill the device.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;

#[derive(thiserror::Error, Debug)]
pub enum OpenedFileError {
    #[error("the tool file could not be read: {0}")]
    Unreadable(#[from] std::io::Error),
    #[error("this is not a tool file: {0}")]
    NotAToolFile(String),
    #[error("the tool is larger than {MAX_ZIP_BYTES} bytes")]
    TooLarge,
    #[error("the tool file is not a tool: {0}")]
    NotATool(#[from] tool::BundleError),
}

/// Android hands over `content://` addresses, which say nothing of the file's
/// name; its intent filter has already picked tool files.
pub fn is_tool_file(url: &Url) -> bool {
    match url.scheme() {
        "file" => url.path().ends_with(&format!(".{EXTENSION}")),
        "content" => true,
        _ => false,
    }
}

/// Linux and Windows open a file with the app by passing it as an argument.
pub fn tool_files_in_args(args: impl IntoIterator<Item = String>, cwd: &Path) -> Vec<Url> {
    args.into_iter()
        .filter_map(|arg| match Url::parse(&arg) {
            Ok(url) if url.scheme() == "file" => Some(url),
            // Links, for the deep-link plugin.
            Ok(_) => None,
            Err(_) => Url::from_file_path(cwd.join(arg)).ok(),
        })
        .filter(is_tool_file)
        .collect()
}

fn url_of(url_or_path: &str) -> Option<Url> {
    let url = match Url::parse(url_or_path) {
        Ok(url) => url,
        Err(_) if Path::new(url_or_path).is_absolute() => Url::from_file_path(url_or_path).ok()?,
        Err(_) => return None,
    };
    is_tool_file(&url).then_some(url)
}

/// Through the fs plugin, which also reads Android's `content://` addresses.
pub fn read(app: &AppHandle, url_or_path: &str) -> Result<ToolBundle, OpenedFileError> {
    let url = url_of(url_or_path)
        .ok_or_else(|| OpenedFileError::NotAToolFile(url_or_path.to_string()))?;
    let file = app
        .fs()
        .open(FilePath::Url(url), OpenOptions::new().read(true).clone())?;
    let mut zip = Vec::new();
    file.take(MAX_ZIP_BYTES + 1).read_to_end(&mut zip)?;
    if zip.len() as u64 > MAX_ZIP_BYTES {
        return Err(OpenedFileError::TooLarge);
    }
    Ok(ToolBundle::from_zip(&zip, MAX_UNPACKED_BYTES)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_files_are_picked_out_of_the_command_line() {
        let cwd = Path::new("/home/marta");
        let found = tool_files_in_args(
            [
                "einesdebutxaca://install?url=https%3A%2F%2Fa.cat%2Fb.tool".to_string(),
                "compra.tool".to_string(),
                "file:///tmp/joc.tool".to_string(),
                "notes.txt".to_string(),
            ],
            cwd,
        );
        assert_eq!(
            found,
            vec![
                Url::parse("file:///home/marta/compra.tool").unwrap(),
                Url::parse("file:///tmp/joc.tool").unwrap(),
            ]
        );
    }

    #[test]
    fn a_tool_file_is_named_by_its_url_or_its_path() {
        assert_eq!(
            url_of("/home/marta/compra.tool"),
            Some(Url::parse("file:///home/marta/compra.tool").unwrap())
        );
        assert!(url_of("file:///tmp/compra.tool").is_some());
        assert!(url_of("content://com.android.providers.downloads/document/12").is_some());
        assert!(url_of("einesdebutxaca://install?url=https%3A%2F%2Fa.cat%2Fb.tool").is_none());
        assert!(url_of("/home/marta/notes.txt").is_none());
    }
}

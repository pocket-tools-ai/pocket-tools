//! Tool files the system hands the app: a `.tool` someone tapped in a chat, in
//! their downloads or in a file manager. They wait here until the UI takes
//! them, as the app may still be starting when the first one arrives.

use std::{io::Read, path::Path, sync::Mutex};

use tool::ToolBundle;

use tauri::{AppHandle, Manager, Url};
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};
use tauri_specta::Event;

use crate::links::MAX_ZIP_BYTES;

pub const EXTENSION: &str = "tool";
/// What a tool file may unpack to, so a stranger's file can't fill the device.
const MAX_UNPACKED_BYTES: u64 = 64 * 1024 * 1024;
/// Tells the UI to take the files that just arrived.
#[derive(serde::Serialize, Clone, specta::Type, Event)]
pub struct ToolFilesOpened;

#[derive(thiserror::Error, Debug)]
pub enum OpenedFileError {
    #[error("the tool file could not be read: {0}")]
    Unreadable(#[from] std::io::Error),
    #[error("the tool is larger than {MAX_ZIP_BYTES} bytes")]
    TooLarge,
    #[error("the tool file is not a tool: {0}")]
    NotATool(#[from] tool::BundleError),
}

#[derive(Default)]
pub struct OpenedFiles(Mutex<Vec<Url>>);

impl OpenedFiles {
    /// Keeps those of `urls` that are tool files, and says whether there were
    /// any. Links are not: the deep-link plugin hands those over.
    pub fn add(&self, urls: impl IntoIterator<Item = Url>) -> bool {
        let mut waiting = self.0.lock().expect("never poisoned");
        let before = waiting.len();
        waiting.extend(urls.into_iter().filter(is_tool_file));
        waiting.len() > before
    }

    pub fn take(&self) -> Vec<Url> {
        std::mem::take(&mut *self.0.lock().expect("never poisoned"))
    }
}

/// Keeps the tool files among `urls` and tells the UI they arrived.
pub fn arrived(app: &AppHandle, urls: impl IntoIterator<Item = Url>) {
    if app.state::<OpenedFiles>().add(urls) {
        let _ = ToolFilesOpened.emit(app);
    }
}

/// Android hands over `content://` addresses, which say nothing of the file's
/// name; its intent filter has already picked tool files.
fn is_tool_file(url: &Url) -> bool {
    match url.scheme() {
        "file" => url.path().ends_with(&format!(".{EXTENSION}")),
        "content" => true,
        _ => false,
    }
}

/// The files among a command line's arguments, which is how Linux and Windows
/// open a file with the app: a path, relative to `cwd`, or a `file://` URL.
pub fn in_args(args: impl IntoIterator<Item = String>, cwd: &Path) -> Vec<Url> {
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

/// The tool file `url_or_path` names, if it is one: a URL the system handed
/// over, or the path of a file dropped on the app.
pub fn tool_file_at(url_or_path: &str) -> Option<Url> {
    let url = match Url::parse(url_or_path) {
        Ok(url) => url,
        Err(_) if Path::new(url_or_path).is_absolute() => Url::from_file_path(url_or_path).ok()?,
        Err(_) => return None,
    };
    is_tool_file(&url).then_some(url)
}

/// Reads the tool file, through the fs plugin, which also reads Android's
/// `content://` addresses: a `.tool` is a zip of the tool's files, only a
/// way to carry them outside the app.
pub fn read(app: &AppHandle, url: Url) -> Result<ToolBundle, OpenedFileError> {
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
        let found = in_args(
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
    fn tool_files_are_told_from_links() {
        assert_eq!(
            tool_file_at("/home/marta/compra.tool"),
            Some(Url::parse("file:///home/marta/compra.tool").unwrap())
        );
        assert!(tool_file_at("file:///tmp/compra.tool").is_some());
        assert!(tool_file_at("content://com.android.providers.downloads/document/12").is_some());
        assert!(
            tool_file_at("einesdebutxaca://install?url=https%3A%2F%2Fa.cat%2Fb.tool").is_none()
        );
        assert!(tool_file_at("/home/marta/notes.txt").is_none());
    }

    #[test]
    fn only_tool_files_are_kept() {
        let opened = OpenedFiles::default();
        assert!(!opened.add([Url::parse("https://einesdebutxaca.cat/").unwrap()]));
        assert!(opened.add([Url::parse("file:///tmp/compra.tool").unwrap()]));
        assert_eq!(
            opened.take(),
            vec![Url::parse("file:///tmp/compra.tool").unwrap()]
        );
        assert!(opened.take().is_empty());
    }
}

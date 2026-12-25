use std::{
    io,
    path::{Path, PathBuf},
};

use tauri::{AppHandle, Manager, Runtime};
use tools_runtime::DataFolder;

/// When `DATA_DIR` is set, isolate the XDG directories under it so desktop
/// instances running side by side don't share WebKitGTK's own databases.
pub fn init_data_dir() {
    if let Ok(data_dir) = std::env::var("DATA_DIR") {
        let data_dir = Path::new(&data_dir);
        // SAFETY: called first thing in `run`, before any other thread exists.
        unsafe {
            std::env::set_var("XDG_DATA_HOME", data_dir.join(".local/share"));
            std::env::set_var("XDG_CACHE_HOME", data_dir.join(".cache"));
            std::env::set_var("XDG_CONFIG_HOME", data_dir.join(".config"));
        }
    }
}

/// Where everything the app stores on the device lives.
#[derive(Clone)]
pub struct FileSystem {
    app_data_dir: PathBuf,
}

impl FileSystem {
    pub fn new<R: Runtime>(handle: &AppHandle<R>) -> io::Result<Self> {
        let app_data_dir = match std::env::var("DATA_DIR") {
            Ok(data_dir) => PathBuf::from(data_dir),
            Err(_) => handle
                .path()
                .app_local_data_dir()
                .map_err(io::Error::other)?,
        };
        Self::from_app_data_dir(app_data_dir)
    }

    pub fn from_app_data_dir(app_data_dir: PathBuf) -> io::Result<Self> {
        std::fs::create_dir_all(&app_data_dir)?;
        Ok(FileSystem { app_data_dir })
    }

    /// What the person's tools are kept in, and the device's key.
    pub fn tools_data_folder(&self) -> io::Result<DataFolder> {
        DataFolder::new(self.app_data_dir.clone())
    }

    /// The record of operations already shown as notifications, every
    /// tool's: the app and the handler of a push both write to it.
    pub fn notified_operations_path(&self) -> PathBuf {
        self.app_data_dir.join("notified-operations.db")
    }

    /// The error reports that wait: for the person to say whether to send
    /// them, or for a connection.
    pub fn error_reports_dir(&self) -> PathBuf {
        self.app_data_dir.join("error-reports")
    }
}

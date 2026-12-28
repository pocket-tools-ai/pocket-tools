use std::{
    io,
    path::{Path, PathBuf},
};

use tauri::{AppHandle, Manager, Runtime};
use tools_runtime::DataFolder;

/// WebKitGTK keeps its own databases in the XDG directories, which instances running side by
/// side must not share.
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

    pub fn tools_data_folder(&self) -> io::Result<DataFolder> {
        DataFolder::new(self.app_data_dir.clone())
    }

    pub fn notified_operations_path(&self) -> PathBuf {
        self.app_data_dir.join("notified-operations.db")
    }

    pub fn error_reports_dir(&self) -> PathBuf {
        self.app_data_dir.join("error-reports")
    }

    pub fn crashes_outside_rust_dir(&self) -> PathBuf {
        self.app_data_dir.join("crashes-outside-rust")
    }
}

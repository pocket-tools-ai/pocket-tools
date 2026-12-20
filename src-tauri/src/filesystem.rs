use std::{
    fs, io,
    path::{Path, PathBuf},
};

use tauri::{AppHandle, Manager, Runtime};
use tool::NetworkId;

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

    /// The app's own node: the personal space.
    pub fn node_dir(&self) -> io::Result<PathBuf> {
        let dir = self.app_data_dir.join("node");
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    // TODO: keep these in the device keystore too.
    /// The device's one key pair, which signs everything it publishes in every
    /// tool.
    pub fn credentials(&self) -> io::Result<tool_node::Credentials> {
        let path = self.app_data_dir.join("credentials.json");
        if let Ok(stored) = fs::read(&path)
            && let Ok(credentials) = serde_json::from_slice(&stored)
        {
            return Ok(credentials);
        }
        let credentials = tool_node::Credentials::generate();
        fs::write(&path, serde_json::to_vec(&credentials)?)?;
        Ok(credentials)
    }

    /// Everything one tool's node stores: every version of the tool keeps
    /// the same one.
    pub fn network_dir(&self, network: NetworkId) -> io::Result<PathBuf> {
        self.dir_among_networks(&network.to_string())
    }

    /// Where a node runs for a tool that is only looked at: a folder of its
    /// own each time, which whoever asks for it removes.
    pub fn passing_network_dir(&self) -> io::Result<PathBuf> {
        self.dir_among_networks(&format!("checking-{}", uuid::Uuid::new_v4().simple()))
    }

    fn dir_among_networks(&self, name: &str) -> io::Result<PathBuf> {
        let dir = self.app_data_dir.join("networks").join(name);
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// The app's iroh-blobs store: the blobs tools' operations name, and the
    /// bundles of installed tools.
    pub fn blob_store_dir(&self) -> PathBuf {
        self.app_data_dir.join("blob-store")
    }

    /// The record of operations already shown as notifications, every
    /// tool's: the app and the handler of a push both write to it.
    pub fn notified_operations_path(&self) -> PathBuf {
        self.app_data_dir.join("notified-operations.db")
    }
}

#[cfg(test)]
impl FileSystem {
    /// Keep the returned folder alive for as long as the file system is used.
    pub fn temporary() -> (tempfile::TempDir, FileSystem) {
        let folder = tempfile::tempdir().unwrap();
        let files = FileSystem::from_app_data_dir(folder.path().into()).unwrap();
        (folder, files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_device_keeps_its_credentials_between_launches() {
        let (_folder, files) = FileSystem::temporary();
        let first = files.credentials().unwrap().verifying_key();
        assert_eq!(files.credentials().unwrap().verifying_key(), first);
    }
}

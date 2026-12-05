use std::{
    fs, io,
    path::{Path, PathBuf},
};

use tauri::{AppHandle, Manager, Runtime};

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

    /// The person's name and avatar, until the personal space holds them.
    pub fn profile_path(&self) -> PathBuf {
        self.app_data_dir.join("profile.json")
    }

    /// The encrypted database with every tool's topics and operations.
    pub fn node_db_path(&self) -> PathBuf {
        self.app_data_dir.join("node.db")
    }

    // TODO: keep this key in the device keystore. Stored beside the database,
    // it only protects against someone who gets the database file alone.
    pub fn node_key(&self) -> io::Result<[u8; 32]> {
        let path = self.app_data_dir.join("node.key");
        if let Ok(stored) = fs::read(&path)
            && let Ok(key) = <[u8; 32]>::try_from(stored.as_slice())
        {
            return Ok(key);
        }
        let mut key = [0u8; 32];
        key[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
        key[16..].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
        fs::write(&path, key)?;
        Ok(key)
    }

    // TODO: keep these in the device keystore too.
    /// The device's one key pair, which signs everything it publishes in every
    /// tool.
    pub fn credentials(&self) -> io::Result<node::Credentials> {
        let path = self.app_data_dir.join("credentials.json");
        if let Ok(stored) = fs::read(&path)
            && let Ok(credentials) = serde_json::from_slice(&stored)
        {
            return Ok(credentials);
        }
        let credentials = node::Credentials::generate();
        fs::write(&path, serde_json::to_vec(&credentials)?)?;
        Ok(credentials)
    }

    /// The p2panda and mailbox databases of one tool's network. Tools that
    /// only look different share it.
    pub fn network_dir(&self, network_id: &str) -> io::Result<PathBuf> {
        let dir = self.app_data_dir.join("networks").join(network_id);
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// One folder per installed tool, named after the tool's id.
    pub fn tools_dir(&self) -> PathBuf {
        self.app_data_dir.join("tools")
    }

    /// One file per blob, named after the hash of its bytes.
    pub fn blobs_dir(&self) -> PathBuf {
        self.app_data_dir.join("blobs")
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

    #[test]
    fn the_node_key_stays_the_same_between_launches() {
        let (_folder, files) = FileSystem::temporary();
        let first = files.node_key().unwrap();
        assert_eq!(files.node_key().unwrap(), first);
    }
}

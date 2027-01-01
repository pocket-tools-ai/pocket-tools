use std::{fs, io, path::PathBuf};

use tool::NetworkId;

#[derive(Clone)]
pub struct DataFolder {
    path: PathBuf,
}

impl DataFolder {
    pub fn new(path: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&path)?;
        Ok(DataFolder { path })
    }

    pub(crate) fn personal_space_dir(&self) -> io::Result<PathBuf> {
        let dir = self.path.join("node");
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    // TODO: keep these in the device keystore too.
    pub fn credentials(&self) -> io::Result<tool_node::Credentials> {
        tool_node::load_or_create_credentials(&self.path)
    }

    pub(crate) fn network_dir(&self, network_id: NetworkId) -> io::Result<PathBuf> {
        self.dir_among_networks(&network_id.to_string())
    }

    /// The caller removes it.
    pub(crate) fn new_temporary_network_dir(&self) -> io::Result<PathBuf> {
        self.dir_among_networks(&format!("checking-{}", uuid::Uuid::new_v4().simple()))
    }

    fn dir_among_networks(&self, name: &str) -> io::Result<PathBuf> {
        let dir = self.networks_dir().join(name);
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub(crate) fn networks_dir(&self) -> PathBuf {
        self.path.join("networks")
    }

    pub(crate) fn blob_store_dir(&self) -> PathBuf {
        self.path.join("blob-store")
    }
}

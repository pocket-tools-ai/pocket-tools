use std::{fs, io, path::PathBuf};

use tool::NetworkId;

/// Where everything the runtime keeps on the device lives.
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
    /// The device's one key pair, which signs everything it publishes in every
    /// tool.
    pub fn credentials(&self) -> io::Result<tool_node::Credentials> {
        let path = self.path.join("credentials.json");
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
    pub(crate) fn network_dir(&self, network: NetworkId) -> io::Result<PathBuf> {
        self.dir_among_networks(&network.to_string())
    }

    /// Where a node runs for a tool that is only looked at: a folder of its
    /// own each time, which whoever asks for it removes.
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

    /// The iroh-blobs store: the blobs tools' operations name, and the
    /// bundles of installed tools.
    pub(crate) fn blob_store_dir(&self) -> PathBuf {
        self.path.join("blob-store")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_device_keeps_its_credentials_between_launches() {
        let folder = tempfile::tempdir().unwrap();
        let data = DataFolder::new(folder.path().into()).unwrap();
        let first = data.credentials().unwrap().verifying_key();
        assert_eq!(data.credentials().unwrap().verifying_key(), first);
    }
}

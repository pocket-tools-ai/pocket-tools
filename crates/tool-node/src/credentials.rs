use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

use p2panda::Credentials;

const CREDENTIALS_FILE: &str = "credentials.json";

/// Fails on a file it cannot read: new credentials in its place would leave the
/// person no longer the author of what they made.
pub fn load_or_create_credentials(dir: &Path) -> io::Result<Credentials> {
    let path = dir.join(CREDENTIALS_FILE);
    match fs::read(&path) {
        Ok(stored) => serde_json::from_slice(&stored).map_err(|error| {
            let why = format!("{} holds no credentials: {error}", path.display());
            io::Error::new(io::ErrorKind::InvalidData, why)
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let credentials = Credentials::generate();
            write_whole_or_not_at_all(&path, &serde_json::to_vec(&credentials)?)?;
            Ok(credentials)
        }
        Err(error) => Err(error),
    }
}

fn write_whole_or_not_at_all(path: &Path, content: &[u8]) -> io::Result<()> {
    let unfinished = path.with_extension("unfinished");
    let mut file = File::create(&unfinished)?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(unfinished, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_keeps_its_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let first = load_or_create_credentials(dir.path()).unwrap();
        let again = load_or_create_credentials(dir.path()).unwrap();
        assert_eq!(again.verifying_key(), first.verifying_key());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn credentials_that_cannot_be_read_are_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CREDENTIALS_FILE);
        fs::write(&path, "{\"half").unwrap();
        let refused = load_or_create_credentials(dir.path()).unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
        assert_eq!(fs::read(&path).unwrap(), b"{\"half");
    }
}
